//! `/api/remote.mux` WebSocket streaming client.

use crate::{AuthSession, DshError, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::{COOKIE, HOST, HeaderValue};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum FollowEvent {
    Ready { client_id: String },
    Snapshot(Value),
    LogEvent(Value),
    AssistantStream(Value),
    HostEvent(Value),
    Other(Value),
}

pub fn build_mux_ws_url(base_url: &str) -> Result<String> {
    let rest = if let Some(r) = base_url.strip_prefix("https://") {
        format!("wss://{r}")
    } else if let Some(r) = base_url.strip_prefix("http://") {
        format!("ws://{r}")
    } else {
        return Err(DshError::InvalidLaunchUrl);
    };
    Ok(format!("{}/api/remote.mux", rest.trim_end_matches('/')))
}

pub fn classify_follow_item(val: &Value) -> FollowEvent {
    match val.get("type").and_then(Value::as_str) {
        Some("snapshot") => FollowEvent::Snapshot(val.clone()),
        Some("event") => FollowEvent::LogEvent(val.get("event").cloned().unwrap_or(Value::Null)),
        Some("assistant-stream") => {
            FollowEvent::AssistantStream(val.get("frame").cloned().unwrap_or(Value::Null))
        }
        _ => FollowEvent::Other(val.clone()),
    }
}

/// Connects to `/api/remote.mux`, completes `$events` ready handshake, opens `session/follow`,
/// and forwards parsed [`FollowEvent`]s until the stream ends or the receiver is dropped.
pub async fn follow_session(
    session: &AuthSession,
    session_id: &str,
) -> Result<mpsc::UnboundedReceiver<Result<FollowEvent>>> {
    let ws_url = build_mux_ws_url(&session.base_url)?;
    let mut req = ws_url
        .into_client_request()
        .map_err(|e| DshError::Protocol(format!("invalid WebSocket request: {e}")))?;
    let cookie_val = HeaderValue::from_str(&session.cookie_header())
        .map_err(|e| DshError::Protocol(format!("invalid cookie header: {e}")))?;
    req.headers_mut().insert(COOKIE, cookie_val);
    if !session.authority.is_empty()
        && let Ok(host_val) = HeaderValue::from_str(&session.authority)
    {
        req.headers_mut().insert(HOST, host_val);
    }

    let (ws_stream, _) = connect_async(req)
        .await
        .map_err(|e| DshError::Protocol(format!("WebSocket connect failed: {e}")))?;
    let (mut write, mut read) = ws_stream.split();

    let events_id = Uuid::new_v4().to_string();
    let follow_id = Uuid::new_v4().to_string();
    let open_events = json!({
        "type": "open",
        "streamId": events_id,
        "endpoint": "$events",
        "payload": { "args": {} },
    });
    write
        .send(Message::Text(open_events.to_string().into()))
        .await
        .map_err(|e| DshError::Protocol(format!("WebSocket send failed: {e}")))?;

    let (tx, rx) = mpsc::unbounded_channel();
    let sid = session_id.to_string();

    tokio::spawn(async move {
        let mut follow_opened = false;
        while let Some(msg) = read.next().await {
            let text = match msg {
                Ok(Message::Text(t)) => t,
                Ok(Message::Ping(p)) => {
                    let _ = write.send(Message::Pong(p)).await;
                    continue;
                }
                Ok(Message::Pong(_)) => continue,
                Ok(Message::Close(_)) => break,
                Ok(Message::Binary(_)) => {
                    let _ = tx.send(Err(DshError::Protocol(
                        "unexpected binary WebSocket message".into(),
                    )));
                    break;
                }
                Ok(_) => continue,
                Err(e) => {
                    let _ = tx.send(Err(DshError::Protocol(format!("WebSocket error: {e}"))));
                    break;
                }
            };

            let frame: Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx.send(Err(DshError::Json(e)));
                    break;
                }
            };
            let stream_id = frame.get("streamId").and_then(Value::as_str).unwrap_or("");
            match frame.get("type").and_then(Value::as_str) {
                Some("item") => {
                    let val = frame.get("value").cloned().unwrap_or(Value::Null);
                    if stream_id == events_id {
                        if val.get("type").and_then(Value::as_str) == Some("ready") {
                            let client_id = val
                                .get("clientId")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string();
                            if tx.send(Ok(FollowEvent::Ready { client_id })).is_err() {
                                break;
                            }
                            if !follow_opened {
                                follow_opened = true;
                                let open_follow = json!({
                                    "type": "open",
                                    "streamId": follow_id,
                                    "endpoint": "session/follow",
                                    "payload": {
                                        "args": {
                                            "request": {
                                                "address": sid,
                                                "assistantStream": true,
                                                "maxMessages": 500,
                                                "turnWindow": { "minMessages": 50, "minTurns": 2 }
                                            }
                                        }
                                    }
                                });
                                if let Err(e) = write
                                    .send(Message::Text(open_follow.to_string().into()))
                                    .await
                                {
                                    let _ = tx.send(Err(DshError::Protocol(format!(
                                        "failed to open session/follow: {e}"
                                    ))));
                                    break;
                                }
                            }
                        } else if tx.send(Ok(FollowEvent::HostEvent(val))).is_err() {
                            break;
                        }
                    } else if stream_id == follow_id
                        && tx.send(Ok(classify_follow_item(&val))).is_err()
                    {
                        break;
                    }
                }
                Some("error") => {
                    let err = frame.get("error");
                    let code = err
                        .and_then(|e| e.get("code"))
                        .and_then(Value::as_str)
                        .unwrap_or("mux_error")
                        .to_string();
                    let message = err
                        .and_then(|e| e.get("message"))
                        .and_then(Value::as_str)
                        .unwrap_or("stream error")
                        .to_string();
                    let details = err.and_then(|e| e.get("details")).cloned();
                    let _ = tx.send(Err(DshError::Remote {
                        code,
                        message,
                        details,
                    }));
                    if stream_id == follow_id || stream_id == events_id {
                        break;
                    }
                }
                Some("end") if stream_id == follow_id => break,
                _ => {}
            }
        }
        let _ = write.close().await;
    });

    Ok(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_ws_urls() {
        assert_eq!(
            build_mux_ws_url("http://127.0.0.1:3080").unwrap(),
            "ws://127.0.0.1:3080/api/remote.mux"
        );
        assert_eq!(
            build_mux_ws_url("https://dsh.example.com/").unwrap(),
            "wss://dsh.example.com/api/remote.mux"
        );
    }
}
