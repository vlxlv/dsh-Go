//! Pure Rust client for the DeepSeek Harness (`dsh web`) HTTP/RPC/Mux API.

pub mod media;
pub mod mux;

use base64::Engine as _;

use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use thiserror::Error;
use url::Url;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DshError {
    #[error("invalid launch URL or missing ?token= parameter")]
    InvalidLaunchUrl,
    #[error("invalid Remote endpoint: {0}")]
    InvalidEndpoint(String),
    #[error("invalid session id")]
    InvalidSessionId,
    #[error("not authenticated; run `dsh-cli login <launch-url>` first")]
    NotAuthenticated,
    #[error("HTTP {status} from {endpoint}: {message}")]
    HttpStatus {
        status: u16,
        endpoint: String,
        message: String,
    },
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("remote error ({code}): {message}")]
    Remote {
        code: String,
        message: String,
        details: Option<Value>,
    },
    #[error("transport error: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, DshError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DshLaunchUrl {
    pub base_url: String,
    pub token: String,
}

impl DshLaunchUrl {
    /// Parses a `dsh web: http://127.0.0.1:3080/?token=...` line or a bare URL.
    pub fn parse(text: &str) -> Result<Self> {
        let candidate = text
            .split_whitespace()
            .find(|part| part.starts_with("http://") || part.starts_with("https://"))
            .ok_or(DshError::InvalidLaunchUrl)?;
        let mut parsed = Url::parse(candidate).map_err(|_| DshError::InvalidLaunchUrl)?;
        let token = parsed
            .query_pairs()
            .find(|(k, _)| k == "token")
            .map(|(_, v)| v.into_owned())
            .filter(|t| !t.is_empty())
            .ok_or(DshError::InvalidLaunchUrl)?;
        parsed.set_query(None);
        parsed.set_fragment(None);
        let base_url = parsed.as_str().trim_end_matches('/').to_string();
        Ok(Self { base_url, token })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSession {
    pub base_url: String,
    pub cookie_name: String,
    pub cookie_value: String,
    pub authority: String,
}

impl AuthSession {
    pub fn cookie_header(&self) -> String {
        format!("{}={}", self.cookie_name, self.cookie_value)
    }

    pub fn default_path() -> Option<PathBuf> {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("dsh-cli").join("auth.json"));
        }
        std::env::var("HOME")
            .ok()
            .filter(|h| !h.is_empty())
            .map(|h| {
                PathBuf::from(h)
                    .join(".config")
                    .join("dsh-cli")
                    .join("auth.json")
            })
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)?;
        let body = serde_json::to_string_pretty(self)?;
        let tmp = parent.join(format!(".auth.{}.tmp", Uuid::new_v4()));
        {
            use std::io::Write;
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut file = opts.open(&tmp)?;
            if let Err(err) = file
                .write_all(body.as_bytes())
                .and_then(|()| file.sync_all())
            {
                drop(file);
                let _ = std::fs::remove_file(&tmp);
                return Err(err.into());
            }
        }
        if let Err(err) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(err.into());
        }
        Ok(())
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                DshError::NotAuthenticated
            } else {
                DshError::Io(e)
            }
        })?;
        Ok(serde_json::from_str(&raw)?)
    }
}

pub fn check_remote_endpoint(endpoint: &str) -> Result<()> {
    let segments: Vec<&str> = endpoint.split('/').collect();
    let valid = !segments.is_empty()
        && segments.iter().all(|s| {
            !s.is_empty()
                && *s != "."
                && *s != ".."
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'.' | b'-'))
        });
    if !valid {
        return Err(DshError::InvalidEndpoint(endpoint.to_string()));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct DshClient {
    http: reqwest::Client,
    session: AuthSession,
}

impl DshClient {
    pub fn new(session: AuthSession) -> Result<Self> {
        let http = reqwest::Client::builder()
            .redirect(Policy::none())
            .build()?;
        Ok(Self { http, session })
    }

    pub fn session(&self) -> &AuthSession {
        &self.session
    }

    /// Exchanges a `dsh web` launch URL (`/?token=...`) for a `dsh-auth-*` cookie.
    pub async fn login(launch: &DshLaunchUrl) -> Result<Self> {
        let http = reqwest::Client::builder()
            .redirect(Policy::none())
            .build()?;
        let mut login_url = Url::parse(&launch.base_url).map_err(|_| DshError::InvalidLaunchUrl)?;
        login_url
            .query_pairs_mut()
            .append_pair("token", &launch.token);
        let authority = match login_url.port() {
            Some(p) => format!("{}:{p}", login_url.host_str().unwrap_or("")),
            None => login_url.host_str().unwrap_or("").to_string(),
        };

        let resp = http.get(login_url).send().await?;
        let status = resp.status().as_u16();
        if !(200..400).contains(&status) {
            let body = resp.text().await.unwrap_or_default();
            return Err(DshError::HttpStatus {
                status,
                endpoint: "login".into(),
                message: body,
            });
        }

        let cookie = resp
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .filter_map(|raw| {
                let nv = raw.split(';').next()?.trim();
                let (name, value) = nv.split_once('=')?;
                name.starts_with("dsh-auth-")
                    .then(|| (name.to_string(), value.to_string()))
            })
            .next()
            .ok_or_else(|| {
                DshError::Protocol("login response did not set a dsh-auth-* cookie".into())
            })?;

        Ok(Self {
            http,
            session: AuthSession {
                base_url: launch.base_url.clone(),
                cookie_name: cookie.0,
                cookie_value: cookie.1,
                authority,
            },
        })
    }

    /// Performs a unary Typert Remote RPC call (`POST /api/<endpoint>`).
    pub async fn rpc(&self, endpoint: &str, args: Value) -> Result<Value> {
        check_remote_endpoint(endpoint)?;
        let rpc_id = Uuid::new_v4().to_string();
        let envelope = json!({
            "type": "client-request",
            "rpcId": rpc_id,
            "method": endpoint,
            "payload": { "args": args },
        });
        let url = format!("{}/api/{endpoint}", self.session.base_url);
        let resp = self
            .http
            .post(url)
            .header(reqwest::header::COOKIE, self.session.cookie_header())
            .json(&envelope)
            .send()
            .await?;

        let status = resp.status().as_u16();
        if status != 200 {
            return Err(DshError::HttpStatus {
                status,
                endpoint: endpoint.into(),
                message: http_status_msg(status, endpoint, resp.text().await.ok().as_deref()),
            });
        }

        let decoded: Value = resp.json().await?;
        parse_rpc_envelope(&decoded, &rpc_id, endpoint)
    }

    pub async fn list_sessions(&self) -> Result<Value> {
        self.rpc("session/list", json!({ "_request": {} })).await
    }

    pub async fn create_session(
        &self,
        cwd: Option<&str>,
        workspace_id: Option<&str>,
        agent_preset: Option<&str>,
    ) -> Result<Value> {
        let mut req = Map::new();
        if let Some(c) = cwd {
            req.insert("cwd".into(), json!(c));
        }
        if let Some(w) = workspace_id {
            req.insert("workspaceId".into(), json!(w));
        }
        if let Some(p) = agent_preset {
            req.insert("agentPreset".into(), json!(p));
        }
        self.rpc("session/create", json!({ "request": Value::Object(req) }))
            .await
    }

    pub async fn rename_session(&self, session_id: &str, title: &str) -> Result<Value> {
        self.rpc(
            "session/rename",
            json!({ "request": { "sessionId": session_id, "title": title } }),
        )
        .await
    }

    pub async fn fork_session(&self, session_id: &str, at_seq: Option<i64>) -> Result<Value> {
        let mut req = Map::new();
        req.insert("sessionId".into(), json!(session_id));
        if let Some(seq) = at_seq {
            req.insert("atSeq".into(), json!(seq));
        }
        self.rpc("session/fork", json!({ "request": Value::Object(req) }))
            .await
    }

    pub async fn search_sessions(&self, query: &str) -> Result<Value> {
        self.rpc("session/search", json!({ "request": { "query": query } }))
            .await
    }

    pub async fn archive_session(&self, session_id: &str, stop_activity: bool) -> Result<Value> {
        self.rpc(
            "workspace/archiveSession",
            json!({ "request": { "sessionId": session_id, "stopActivity": stop_activity } }),
        )
        .await
    }

    pub async fn unarchive_session(&self, session_id: &str) -> Result<Value> {
        self.rpc(
            "workspace/unarchiveSession",
            json!({ "request": { "sessionId": session_id } }),
        )
        .await
    }

    pub async fn history(
        &self,
        session_id: &str,
        through_seq: i64,
        before_seq: Option<i64>,
        max_messages: Option<i64>,
    ) -> Result<Value> {
        let mut req = Map::new();
        req.insert("address".into(), json!(session_id));
        req.insert("throughSeq".into(), json!(through_seq));
        if let Some(b) = before_seq {
            req.insert("beforeSeq".into(), json!(b));
        }
        if let Some(m) = max_messages {
            req.insert("maxMessages".into(), json!(m));
        }
        self.rpc("session/page", json!({ "request": Value::Object(req) }))
            .await
    }

    /// Submits a text prompt (`session/prompt`) with optional uploaded file receipts.
    pub async fn prompt(&self, session_id: &str, text: &str, mode: &str) -> Result<String> {
        self.prompt_with_files(session_id, text, mode, &[]).await
    }

    pub async fn prompt_with_files(
        &self,
        session_id: &str,
        text: &str,
        mode: &str,
        file_receipt_ids: &[String],
    ) -> Result<String> {
        let request_id = Uuid::new_v4().to_string();
        let mut content = Vec::new();
        if !text.is_empty() {
            content.push(json!({ "type": "text", "text": text }));
        }
        for rid in file_receipt_ids {
            content.push(json!({ "type": "file", "receiptId": rid }));
        }
        self.rpc(
            "session/prompt",
            json!({
                "request": {
                    "requestId": request_id,
                    "sessionId": session_id,
                    "mode": mode,
                    "content": content,
                }
            }),
        )
        .await?;
        Ok(request_id)
    }

    pub async fn create_workspace(&self, path: &str) -> Result<Value> {
        self.rpc("workspace/create", json!({ "request": { "path": path } }))
            .await
    }

    pub async fn list_directory(&self, path: Option<&str>) -> Result<Value> {
        let mut args = Map::new();
        if let Some(p) = path {
            args.insert("path".into(), json!(p));
        }
        self.rpc("directoryPicker/list", Value::Object(args)).await
    }

    pub async fn describe_credentials(&self, refs: &[String]) -> Result<Value> {
        self.rpc("credentials/describe", json!({ "refs": refs }))
            .await
    }

    pub async fn set_credential(&self, ref_name: &str, value: &str) -> Result<Value> {
        self.rpc(
            "credentials/set",
            json!({ "ref": ref_name, "value": value }),
        )
        .await
    }

    pub async fn unset_credential(&self, ref_name: &str) -> Result<Value> {
        self.rpc("credentials/unset", json!({ "ref": ref_name }))
            .await
    }

    /// Uploads file bytes via `/api/session/uploadFileBinary`, falling back to `fileUploads/upload` on 404.
    pub async fn upload_file(
        &self,
        session_id: &str,
        bytes: &[u8],
        name: Option<&str>,
    ) -> Result<Value> {
        let mut url = Url::parse(&format!(
            "{}/api/session/uploadFileBinary",
            self.session.base_url
        ))
        .map_err(|_| DshError::InvalidLaunchUrl)?;
        {
            let mut qp = url.query_pairs_mut();
            qp.append_pair("sessionId", session_id);
            if let Some(n) = name {
                qp.append_pair("name", n);
            }
        }
        let resp = self
            .http
            .post(url)
            .header(reqwest::header::COOKIE, self.session.cookie_header())
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(bytes.to_vec())
            .send()
            .await?;
        let status = resp.status().as_u16();
        if status == 200 {
            let decoded: Value = resp.json().await?;
            if decoded.get("ok").and_then(Value::as_bool) != Some(true) {
                return Err(DshError::Protocol(
                    "uploadFileBinary returned ok != true".into(),
                ));
            }
            return Ok(decoded.get("value").cloned().unwrap_or(Value::Null));
        }
        if status != 404 {
            return Err(DshError::HttpStatus {
                status,
                endpoint: "session/uploadFileBinary".into(),
                message: http_status_msg(status, "session/uploadFileBinary", None),
            });
        }
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        let mut req = Map::new();
        req.insert("data".into(), json!(encoded));
        if let Some(n) = name {
            req.insert("name".into(), json!(n));
        }
        self.rpc(
            "fileUploads/upload",
            json!({ "agentId": session_id, "request": Value::Object(req) }),
        )
        .await
    }

    pub async fn cancel(&self, session_id: &str) -> Result<Value> {
        self.rpc(
            "session/cancel",
            json!({ "request": { "sessionId": session_id } }),
        )
        .await
    }

    pub async fn model_catalog(&self) -> Result<Value> {
        self.rpc("session/modelCatalog", json!({})).await
    }

    pub async fn select_model(
        &self,
        session_id: &str,
        provider: &str,
        model: &str,
        reasoning_effort: Option<&str>,
    ) -> Result<Value> {
        let mut req = Map::new();
        req.insert("sessionId".into(), json!(session_id));
        req.insert("provider".into(), json!(provider));
        req.insert("model".into(), json!(model));
        if let Some(e) = reasoning_effort {
            req.insert("reasoningEffort".into(), json!(e));
        }
        self.rpc(
            "session/selectModel",
            json!({ "request": Value::Object(req) }),
        )
        .await
    }

    pub async fn list_providers(&self) -> Result<Value> {
        self.rpc("llm/listProviders", json!({})).await
    }

    pub async fn supports_session_deletion(&self) -> Result<bool> {
        let url = format!("{}/dsh-go/v1/sessions/deletion", self.session.base_url);
        let resp = self
            .http
            .get(url)
            .header(reqwest::header::COOKIE, self.session.cookie_header())
            .send()
            .await?;
        let status = resp.status().as_u16();
        if matches!(status, 404 | 405 | 501) {
            return Ok(false);
        }
        if status != 200 {
            return Err(DshError::HttpStatus {
                status,
                endpoint: "/dsh-go/v1/sessions/deletion".into(),
                message: "session deletion capability unavailable".into(),
            });
        }
        let body: Value = resp.json().await?;
        Ok(body.get("version").and_then(Value::as_i64) == Some(1)
            && body.get("supported").and_then(Value::as_bool) == Some(true))
    }

    pub async fn delete_session_permanently(&self, session_id: &str) -> Result<()> {
        if session_id.is_empty()
            || session_id.len() > 256
            || session_id.bytes().any(|b| b < 0x20 || b == 0x7f)
        {
            return Err(DshError::InvalidSessionId);
        }
        let url = format!("{}/dsh-go/v1/sessions/delete", self.session.base_url);
        let resp = self
            .http
            .post(url)
            .header(reqwest::header::COOKIE, self.session.cookie_header())
            .json(&json!({ "sessionId": session_id }))
            .send()
            .await?;
        let status = resp.status().as_u16();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if status != 200 {
            if let Some(code) = body
                .get("error")
                .and_then(|e| e.get("code"))
                .and_then(Value::as_str)
                .filter(|c| !c.is_empty() && c.len() <= 80)
            {
                return Err(DshError::Remote {
                    code: code.into(),
                    message: "Host refused session deletion".into(),
                    details: None,
                });
            }
            return Err(DshError::HttpStatus {
                status,
                endpoint: "/dsh-go/v1/sessions/delete".into(),
                message: "session deletion failed".into(),
            });
        }
        if body.get("deleted").and_then(Value::as_bool) != Some(true)
            || body.get("sessionId").and_then(Value::as_str) != Some(session_id)
        {
            return Err(DshError::Protocol(
                "session deletion reply did not confirm the requested session".into(),
            ));
        }
        Ok(())
    }

    pub async fn follow(
        &self,
        session_id: &str,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<Result<mux::FollowEvent>>> {
        mux::follow_session(&self.session, session_id).await
    }

    /// Answers a `$events` waterfall (`$events/result`).
    pub async fn respond_host_event(
        &self,
        client_id: &str,
        event_id: &str,
        outcome: Value,
    ) -> Result<Value> {
        self.rpc(
            "$events/result",
            json!({ "clientId": client_id, "eventId": event_id, "outcome": outcome }),
        )
        .await
    }

    pub async fn respond_approval(
        &self,
        client_id: &str,
        event_id: &str,
        decision: &str,
    ) -> Result<Value> {
        let outcome = if decision == "next" {
            json!({ "kind": "next" })
        } else {
            json!({ "kind": "result", "value": decision })
        };
        self.respond_host_event(client_id, event_id, outcome).await
    }

    pub async fn answer_question(
        &self,
        client_id: &str,
        event_id: &str,
        answers: Value,
    ) -> Result<Value> {
        self.respond_host_event(
            client_id,
            event_id,
            json!({ "kind": "result", "value": { "answers": answers } }),
        )
        .await
    }

    pub async fn execute_command(&self, session_id: &str, line: &str) -> Result<Value> {
        self.rpc(
            "commands/execute",
            json!({ "agentId": session_id, "line": line, "submittedAttachments": [] }),
        )
        .await
    }
}

fn http_status_msg(status: u16, endpoint: &str, body: Option<&str>) -> String {
    match status {
        401 => "not authenticated (missing/expired cookie or Host mismatch); log in again".into(),
        403 => "request refused by Host/Origin trust fence".into(),
        404 => format!("endpoint {endpoint} is not served by this Host"),
        415 => "Host rejected content type".into(),
        _ => body.unwrap_or("").to_string(),
    }
}

pub fn parse_rpc_envelope(decoded: &Value, rpc_id: &str, endpoint: &str) -> Result<Value> {
    if decoded.get("type").and_then(Value::as_str) != Some("server-response") {
        return Err(DshError::Protocol(format!(
            "{endpoint}: invalid server-response envelope"
        )));
    }
    let echoed = decoded.get("rpcId").and_then(Value::as_str);
    let result = decoded
        .get("result")
        .and_then(Value::as_object)
        .ok_or_else(|| DshError::Protocol(format!("{endpoint}: server-response without result")))?;
    if result.get("ok").and_then(Value::as_bool) == Some(true) {
        if echoed != Some(rpc_id) {
            return Err(DshError::Protocol(format!(
                "{endpoint}: rpcId mismatch (sent {rpc_id}, got {echoed:?})"
            )));
        }
        return Ok(result.get("value").cloned().unwrap_or(Value::Null));
    }
    if result.get("ok").and_then(Value::as_bool) == Some(false) {
        let err = result.get("error").and_then(Value::as_object);
        let code = err
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        let message = err
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("remote call failed")
            .to_string();
        let details = err.and_then(|e| e.get("details")).cloned();
        return Err(DshError::Remote {
            code,
            message,
            details,
        });
    }
    Err(DshError::Protocol(format!(
        "{endpoint}: result is neither ok nor error"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_launch_url_from_log_line() {
        let url = DshLaunchUrl::parse("dsh web: http://127.0.0.1:3080/?token=abc123").unwrap();
        assert_eq!(url.base_url, "http://127.0.0.1:3080");
        assert_eq!(url.token, "abc123");
        assert!(DshLaunchUrl::parse("http://127.0.0.1:3080/").is_err());
    }

    #[test]
    fn validates_remote_endpoints() {
        assert!(check_remote_endpoint("session/list").is_ok());
        assert!(check_remote_endpoint("$events/result").is_ok());
        assert!(check_remote_endpoint("../etc/passwd").is_err());
        assert!(check_remote_endpoint("").is_err());
    }

    #[test]
    fn parses_ok_and_error_envelopes() {
        let ok = json!({
            "type": "server-response",
            "rpcId": "r1",
            "result": { "ok": true, "value": { "items": [] } }
        });
        assert_eq!(
            parse_rpc_envelope(&ok, "r1", "session/list").unwrap(),
            json!({ "items": [] })
        );

        let err = json!({
            "type": "server-response",
            "rpcId": "invalid-request",
            "result": { "ok": false, "error": { "code": "bad_args", "message": "missing id" } }
        });
        assert!(matches!(
            parse_rpc_envelope(&err, "r1", "session/rename"),
            Err(DshError::Remote { .. })
        ));
    }

    #[test]
    fn saves_and_loads_auth_atomically() {
        let dir = std::env::temp_dir().join(format!("dsh-auth-test-{}", Uuid::new_v4()));
        let path = dir.join("auth.json");
        let first = AuthSession {
            base_url: "http://127.0.0.1:3080".into(),
            cookie_name: "dsh-auth-a".into(),
            cookie_value: "v1".into(),
            authority: "127.0.0.1:3080".into(),
        };
        first.save_to(&path).unwrap();
        let updated = AuthSession {
            cookie_value: "v2".into(),
            ..first
        };
        updated.save_to(&path).unwrap();

        let loaded = AuthSession::load_from(&path).unwrap();
        assert_eq!(loaded.cookie_value, "v2");
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(entries.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
