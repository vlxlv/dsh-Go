use base64::Engine as _;
use dsh_client::mux::{FollowEvent, HostEventKind};
use dsh_client::{DshClient, DshLaunchUrl};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

#[derive(Default)]
struct Recorded {
    rpc_calls: Vec<(String, Value)>,
    binary_uploads: Vec<(String, Vec<u8>)>,
    deleted_sessions: Vec<String>,
    ws_cookie: Option<String>,
    ws_host: Option<String>,
    fail_binary_upload_with_404: bool,
}

struct PrefixedStream {
    prefix: Vec<u8>,
    pos: usize,
    inner: TcpStream,
}

impl AsyncRead for PrefixedStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.pos < self.prefix.len() {
            let avail = &self.prefix[self.pos..];
            let n = avail.len().min(buf.remaining());
            buf.put_slice(&avail[..n]);
            self.pos += n;
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for PrefixedStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, data)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

async fn start_mock_server(state: Arc<Mutex<Recorded>>) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let state = Arc::clone(&state);
            tokio::spawn(async move {
                let _ = handle_connection(stream, state).await;
            });
        }
    });
    (format!("http://{addr}"), handle)
}

async fn handle_connection(mut stream: TcpStream, state: Arc<Mutex<Recorded>>) -> io::Result<()> {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(());
        }
        raw.extend_from_slice(&chunk[..n]);
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if raw.len() > 64 * 1024 {
            return Ok(());
        }
    };

    let head_str = String::from_utf8_lossy(&raw[..header_end]);
    let mut lines = head_str.split("\r\n");
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");

    let mut cookie = None;
    let mut host = None;
    let mut content_length = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let k_lower = k.trim().to_ascii_lowercase();
            let v_trim = v.trim().to_string();
            match k_lower.as_str() {
                "cookie" => cookie = Some(v_trim),
                "host" => host = Some(v_trim),
                "content-length" => content_length = v_trim.parse().unwrap_or(0),
                _ => {}
            }
        }
    }

    if method == "GET" && target == "/api/remote.mux" {
        {
            let mut s = state.lock().unwrap();
            s.ws_cookie = cookie;
            s.ws_host = host;
        }
        let prefixed = PrefixedStream {
            prefix: raw,
            pos: 0,
            inner: stream,
        };
        if let Ok(ws) = accept_async(prefixed).await {
            handle_ws(ws).await;
        }
        return Ok(());
    }

    let mut body = raw[header_end..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_length);

    if method == "GET" && target == "/?token=secret-token" {
        let resp = "HTTP/1.1 200 OK\r\nSet-Cookie: dsh-auth-mock=cookie-val-123; HttpOnly; Path=/\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
        stream.write_all(resp.as_bytes()).await?;
        stream.shutdown().await?;
        return Ok(());
    }

    if cookie.as_deref() != Some("dsh-auth-mock=cookie-val-123") {
        write_json_response(&mut stream, 401, &json!({ "error": "unauthorized" })).await?;
        return Ok(());
    }

    if method == "GET" && target == "/dsh-go/v1/sessions/deletion" {
        write_json_response(
            &mut stream,
            200,
            &json!({ "version": 1, "supported": true }),
        )
        .await?;
        return Ok(());
    }

    if method == "POST" && target == "/dsh-go/v1/sessions/delete" {
        let req_json: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let sid = req_json
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        state.lock().unwrap().deleted_sessions.push(sid.clone());
        write_json_response(
            &mut stream,
            200,
            &json!({ "deleted": true, "sessionId": sid }),
        )
        .await?;
        return Ok(());
    }

    if method == "POST" && target.starts_with("/api/session/uploadFileBinary") {
        let fail_404 = state.lock().unwrap().fail_binary_upload_with_404;
        if fail_404 {
            write_json_response(&mut stream, 404, &json!({ "error": "not found" })).await?;
            return Ok(());
        }
        state
            .lock()
            .unwrap()
            .binary_uploads
            .push((target.to_string(), body));
        write_json_response(
            &mut stream,
            200,
            &json!({ "ok": true, "value": { "receiptId": "rcpt-bin-1" } }),
        )
        .await?;
        return Ok(());
    }

    if method == "POST"
        && let Some(endpoint) = target.strip_prefix("/api/")
    {
        let env: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let rpc_id = env
            .get("rpcId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let args = env
            .get("payload")
            .and_then(|p| p.get("args"))
            .cloned()
            .unwrap_or(Value::Null);
        state
            .lock()
            .unwrap()
            .rpc_calls
            .push((endpoint.to_string(), args));

        let value = match endpoint {
            "session/list" => json!({ "items": [{ "id": "sess-1", "title": "Mock Session" }] }),
            "fileUploads/upload" => json!({ "receiptId": "rcpt-rpc-2" }),
            "session/prompt" => json!({ "accepted": true }),
            "$events/result" => json!({ "accepted": true }),
            _ => json!({ "echoEndpoint": endpoint }),
        };
        let reply = json!({
            "type": "server-response",
            "rpcId": rpc_id,
            "result": { "ok": true, "value": value },
        });
        write_json_response(&mut stream, 200, &reply).await?;
        return Ok(());
    }

    write_json_response(&mut stream, 404, &json!({ "error": "unhandled" })).await
}

async fn write_json_response(stream: &mut TcpStream, status: u16, body: &Value) -> io::Result<()> {
    let payload = body.to_string();
    let reason = match status {
        200 => "OK",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(payload.as_bytes()).await?;
    stream.shutdown().await
}

async fn handle_ws(ws: tokio_tungstenite::WebSocketStream<PrefixedStream>) {
    let (mut write, mut read) = ws.split();
    let Some(Ok(Message::Text(first))) = read.next().await else {
        return;
    };
    let ev_open: Value = serde_json::from_str(&first).unwrap();
    assert_eq!(ev_open["type"], "open");
    assert_eq!(ev_open["endpoint"], "$events");
    let events_id = ev_open["streamId"].as_str().unwrap().to_string();

    let ready = json!({
        "type": "item",
        "streamId": events_id,
        "value": { "type": "ready", "clientId": "cid-42" },
    });
    write
        .send(Message::Text(ready.to_string().into()))
        .await
        .unwrap();

    let Some(Ok(Message::Text(second))) = read.next().await else {
        return;
    };
    let follow_open: Value = serde_json::from_str(&second).unwrap();
    assert_eq!(follow_open["type"], "open");
    assert_eq!(follow_open["endpoint"], "session/follow");
    assert_eq!(
        follow_open["payload"]["args"]["request"]["address"],
        "sess-1"
    );
    let follow_id = follow_open["streamId"].as_str().unwrap().to_string();

    let frames = vec![
        json!({
            "type": "item",
            "streamId": follow_id,
            "value": { "type": "snapshot", "items": [] },
        }),
        json!({
            "type": "item",
            "streamId": events_id,
            "value": {
                "type": "waterfall",
                "event": "approval/request",
                "eventId": "ev-1",
                "agentId": "sess-1",
                "request": { "toolName": "bash", "reason": "list dir" },
            },
        }),
        json!({
            "type": "item",
            "streamId": follow_id,
            "value": {
                "type": "assistant-stream",
                "frame": {
                    "type": "chunk",
                    "chunk": { "type": "text-delta", "text": "hello " },
                },
            },
        }),
        json!({
            "type": "item",
            "streamId": follow_id,
            "value": { "type": "event", "event": { "type": "turn/end" } },
        }),
        json!({ "type": "end", "streamId": follow_id }),
    ];

    for frame in frames {
        write
            .send(Message::Text(frame.to_string().into()))
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn login_rpc_upload_and_deletion_e2e() {
    let state = Arc::new(Mutex::new(Recorded::default()));
    let (base_url, server) = start_mock_server(Arc::clone(&state)).await;

    let launch = DshLaunchUrl::parse(&format!("dsh web: {base_url}/?token=secret-token")).unwrap();
    let client = DshClient::login(&launch).await.unwrap();
    assert_eq!(client.session().cookie_name, "dsh-auth-mock");
    assert_eq!(client.session().cookie_value, "cookie-val-123");

    let sessions = client.list_sessions().await.unwrap();
    assert_eq!(sessions["items"][0]["id"], "sess-1");

    let bin_receipt = client
        .upload_file("sess-1", b"hello-file", Some("note.txt"))
        .await
        .unwrap();
    assert_eq!(bin_receipt["receiptId"], "rcpt-bin-1");

    state.lock().unwrap().fail_binary_upload_with_404 = true;
    let rpc_receipt = client
        .upload_file("sess-1", b"fallback-data", Some("fb.bin"))
        .await
        .unwrap();
    assert_eq!(rpc_receipt["receiptId"], "rcpt-rpc-2");

    client
        .prompt_with_files("sess-1", "analyze", "queue", &["rcpt-bin-1".into()])
        .await
        .unwrap();

    assert!(client.supports_session_deletion().await.unwrap());
    client.delete_session_permanently("sess-1").await.unwrap();

    let s = state.lock().unwrap();
    assert_eq!(s.binary_uploads.len(), 1);
    assert_eq!(s.binary_uploads[0].1, b"hello-file");
    assert!(
        s.binary_uploads[0]
            .0
            .contains("sessionId=sess-1&name=note.txt")
    );
    assert_eq!(s.deleted_sessions, vec!["sess-1"]);

    let upload_rpc = s
        .rpc_calls
        .iter()
        .find(|(ep, _)| ep == "fileUploads/upload")
        .unwrap();
    assert_eq!(
        upload_rpc.1["request"]["data"],
        base64::engine::general_purpose::STANDARD.encode(b"fallback-data")
    );

    let prompt_rpc = s
        .rpc_calls
        .iter()
        .find(|(ep, _)| ep == "session/prompt")
        .unwrap();
    assert_eq!(
        prompt_rpc.1["request"]["content"],
        json!([
            { "type": "text", "text": "analyze" },
            { "type": "file", "receiptId": "rcpt-bin-1" },
        ])
    );

    server.abort();
}

#[tokio::test]
async fn mux_follow_and_host_approval_e2e() {
    let state = Arc::new(Mutex::new(Recorded::default()));
    let (base_url, server) = start_mock_server(Arc::clone(&state)).await;

    let launch = DshLaunchUrl::parse(&format!("{base_url}/?token=secret-token")).unwrap();
    let client = DshClient::login(&launch).await.unwrap();

    let mut rx = client.follow("sess-1").await.unwrap();
    let mut client_id = String::new();
    let mut saw_snapshot = false;
    let mut saw_approval = false;
    let mut saw_text_delta = false;
    let mut saw_turn_end = false;

    while let Some(item) = rx.recv().await {
        match item.unwrap() {
            FollowEvent::Ready { client_id: cid } => client_id = cid,
            FollowEvent::Snapshot(_) => saw_snapshot = true,
            FollowEvent::HostEvent(HostEventKind::Approval(req)) => {
                saw_approval = true;
                assert_eq!(req.tool_name, "bash");
                client
                    .respond_approval(&client_id, &req.event_id, "allow")
                    .await
                    .unwrap();
            }
            FollowEvent::AssistantStream(frame) if frame["chunk"]["text"] == "hello " => {
                saw_text_delta = true;
            }
            FollowEvent::LogEvent(ev) if ev["type"] == "turn/end" => {
                saw_turn_end = true;
            }
            _ => {}
        }
    }

    assert_eq!(client_id, "cid-42");
    assert!(saw_snapshot);
    assert!(saw_approval);
    assert!(saw_text_delta);
    assert!(saw_turn_end);

    let s = state.lock().unwrap();
    assert_eq!(s.ws_cookie.as_deref(), Some("dsh-auth-mock=cookie-val-123"));
    assert!(s.ws_host.is_some());
    let approval_rpc = s
        .rpc_calls
        .iter()
        .find(|(ep, _)| ep == "$events/result")
        .unwrap();
    assert_eq!(approval_rpc.1["clientId"], "cid-42");
    assert_eq!(approval_rpc.1["eventId"], "ev-1");
    assert_eq!(approval_rpc.1["outcome"]["kind"], "result");
    assert_eq!(approval_rpc.1["outcome"]["value"], "allow");

    server.abort();
}
