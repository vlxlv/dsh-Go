use clap::{Parser, Subcommand, ValueEnum};
use dsh_client::mux::FollowEvent;
use dsh_client::{AuthSession, DshClient, DshLaunchUrl};
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "dsh-cli",
    about = "Pure Rust CLI for DeepSeek Harness (dsh-Go)"
)]
struct Cli {
    /// Path to auth session file (defaults to ~/.config/dsh-cli/auth.json)
    #[arg(long, global = true, env = "DSH_CLI_AUTH")]
    auth_file: Option<PathBuf>,

    /// Emit raw JSON responses / NDJSON stream events
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Authenticate with a `dsh web` launch URL (`http://host:port/?token=...`)
    Login {
        /// Launch URL or full `dsh web: <url>` output line
        url: String,
    },
    /// Show saved connection status and verify session/list
    Status,
    /// Manage DSH sessions
    Sessions {
        #[command(subcommand)]
        action: SessionAction,
    },
    /// Fetch paginated session history (`session/page`)
    History {
        session_id: String,
        #[arg(long, default_value_t = 1_000_000)]
        through_seq: i64,
        #[arg(long)]
        before_seq: Option<i64>,
        #[arg(long)]
        limit: Option<i64>,
    },
    /// Watch live session events over `/api/remote.mux`
    Watch { session_id: String },
    /// Send a prompt to a session
    Chat {
        session_id: String,
        prompt: String,
        #[arg(long, value_enum, default_value_t = PromptMode::Queue)]
        mode: PromptMode,
        /// Stream live response over `/api/remote.mux` until the turn ends
        #[arg(long)]
        stream: bool,
    },
    /// Cancel an active turn in a session
    Cancel { session_id: String },
    /// List available models
    Models,
    /// Switch the model for a session
    UseModel {
        session_id: String,
        provider: String,
        model: String,
        #[arg(long)]
        effort: Option<String>,
    },
    /// List configured LLM providers
    Providers,
    /// Call any Typert Remote RPC endpoint (`POST /api/<endpoint>`)
    Rpc {
        endpoint: String,
        #[arg(long, default_value = "{}")]
        args: String,
    },
}

#[derive(Subcommand)]
enum SessionAction {
    /// List sessions
    List,
    /// Create a new session
    Create {
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long)]
        workspace_id: Option<String>,
        #[arg(long)]
        agent_preset: Option<String>,
    },
    /// Rename a session
    Rename { session_id: String, title: String },
    /// Fork a session
    Fork {
        session_id: String,
        #[arg(long)]
        at_seq: Option<i64>,
    },
    /// Search sessions
    Search { query: String },
    /// Archive a session
    Archive {
        session_id: String,
        #[arg(long)]
        stop_activity: bool,
    },
    /// Unarchive a session
    Unarchive { session_id: String },
    /// Permanently delete a session (requires dsh-go bridge capability)
    Delete {
        session_id: String,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Copy, Clone, ValueEnum)]
enum PromptMode {
    Queue,
    Steer,
}

impl PromptMode {
    fn as_wire(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Steer => "steer",
        }
    }
}

fn auth_path(override_path: Option<PathBuf>) -> Result<PathBuf, String> {
    override_path
        .or_else(AuthSession::default_path)
        .ok_or_else(|| "cannot determine auth config path; pass --auth-file".to_string())
}

fn load_client(override_path: Option<PathBuf>) -> Result<DshClient, String> {
    let path = auth_path(override_path)?;
    let session = AuthSession::load_from(&path).map_err(|e| e.to_string())?;
    DshClient::new(session).map_err(|e| e.to_string())
}

fn print_value(val: &Value) {
    println!("{}", serde_json::to_string_pretty(val).unwrap_or_default());
}

fn handle_stream_event(ev: &FollowEvent, raw_json: bool) -> bool {
    match ev {
        FollowEvent::Ready { client_id } => {
            if raw_json {
                println!("{}", json!({"type": "ready", "clientId": client_id}));
            }
        }
        FollowEvent::Snapshot(v) => {
            if raw_json {
                println!("{v}");
            }
        }
        FollowEvent::AssistantStream(frame) => {
            if raw_json {
                println!("{frame}");
                return false;
            }
            if frame.get("type").and_then(Value::as_str) == Some("chunk")
                && let Some(chunk) = frame.get("chunk")
            {
                match chunk.get("type").and_then(Value::as_str) {
                    Some("text-delta") | Some("reasoning-delta") => {
                        if let Some(t) = chunk.get("text").and_then(Value::as_str) {
                            print!("{t}");
                            let _ = std::io::stdout().flush();
                        }
                    }
                    Some("tool-call-delta") => {
                        if let Some(name) = chunk.get("name").and_then(Value::as_str) {
                            eprint!("\n[tool: {name}] ");
                            let _ = std::io::stderr().flush();
                        }
                    }
                    _ => {}
                }
            }
        }
        FollowEvent::LogEvent(ev_val) => {
            if raw_json {
                println!("{ev_val}");
            }
            if ev_val.get("type").and_then(Value::as_str) == Some("turn/end") {
                if !raw_json {
                    println!();
                }
                return true;
            }
        }
        FollowEvent::HostEvent(v) | FollowEvent::Other(v) => {
            if raw_json {
                println!("{v}");
            }
        }
    }
    false
}

async fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Commands::Login { url } => {
            let launch = DshLaunchUrl::parse(&url).map_err(|e| e.to_string())?;
            let client = DshClient::login(&launch).await.map_err(|e| e.to_string())?;
            let path = auth_path(cli.auth_file)?;
            client.session().save_to(&path).map_err(|e| e.to_string())?;
            if cli.json {
                print_value(&json!({
                    "status": "authenticated",
                    "base_url": client.session().base_url,
                    "authority": client.session().authority,
                    "auth_file": path,
                }));
            } else {
                println!(
                    "Logged in to {} (saved to {})",
                    client.session().base_url,
                    path.display()
                );
            }
        }
        Commands::Status => {
            let client = load_client(cli.auth_file)?;
            let sessions = client.list_sessions().await.map_err(|e| e.to_string())?;
            let count = sessions
                .get("items")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            if cli.json {
                print_value(&json!({
                    "base_url": client.session().base_url,
                    "authority": client.session().authority,
                    "sessions": count,
                }));
            } else {
                println!(
                    "Connected to {} ({} sessions)",
                    client.session().base_url,
                    count
                );
            }
        }
        Commands::Sessions { action } => {
            let client = load_client(cli.auth_file)?;
            match action {
                SessionAction::List => {
                    print_value(&client.list_sessions().await.map_err(|e| e.to_string())?);
                }
                SessionAction::Create {
                    cwd,
                    workspace_id,
                    agent_preset,
                } => {
                    let out = client
                        .create_session(
                            cwd.as_deref(),
                            workspace_id.as_deref(),
                            agent_preset.as_deref(),
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                    print_value(&out);
                }
                SessionAction::Rename { session_id, title } => {
                    print_value(
                        &client
                            .rename_session(&session_id, &title)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
                SessionAction::Fork { session_id, at_seq } => {
                    print_value(
                        &client
                            .fork_session(&session_id, at_seq)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
                SessionAction::Search { query } => {
                    print_value(
                        &client
                            .search_sessions(&query)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
                SessionAction::Archive {
                    session_id,
                    stop_activity,
                } => {
                    print_value(
                        &client
                            .archive_session(&session_id, stop_activity)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
                SessionAction::Unarchive { session_id } => {
                    print_value(
                        &client
                            .unarchive_session(&session_id)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
                SessionAction::Delete { session_id, yes } => {
                    if !yes {
                        return Err("pass --yes to confirm permanent session deletion".into());
                    }
                    if !client
                        .supports_session_deletion()
                        .await
                        .map_err(|e| e.to_string())?
                    {
                        return Err("Host does not support permanent session deletion".into());
                    }
                    client
                        .delete_session_permanently(&session_id)
                        .await
                        .map_err(|e| e.to_string())?;
                    print_value(&json!({"deleted": true, "sessionId": session_id}));
                }
            }
        }
        Commands::History {
            session_id,
            through_seq,
            before_seq,
            limit,
        } => {
            let client = load_client(cli.auth_file)?;
            let out = client
                .history(&session_id, through_seq, before_seq, limit)
                .await
                .map_err(|e| e.to_string())?;
            print_value(&out);
        }
        Commands::Watch { session_id } => {
            let client = load_client(cli.auth_file)?;
            let mut rx = client
                .follow(&session_id)
                .await
                .map_err(|e| e.to_string())?;
            while let Some(item) = rx.recv().await {
                let ev = item.map_err(|e| e.to_string())?;
                handle_stream_event(&ev, cli.json);
            }
        }
        Commands::Chat {
            session_id,
            prompt,
            mode,
            stream,
        } => {
            let client = load_client(cli.auth_file)?;
            if !stream {
                let req_id = client
                    .prompt(&session_id, &prompt, mode.as_wire())
                    .await
                    .map_err(|e| e.to_string())?;
                print_value(&json!({ "requestId": req_id, "sessionId": session_id }));
            } else {
                let mut rx = client
                    .follow(&session_id)
                    .await
                    .map_err(|e| e.to_string())?;
                let mut sent = false;
                while let Some(item) = rx.recv().await {
                    let ev = item.map_err(|e| e.to_string())?;
                    if !sent && matches!(ev, FollowEvent::Snapshot(_)) {
                        sent = true;
                        client
                            .prompt(&session_id, &prompt, mode.as_wire())
                            .await
                            .map_err(|e| e.to_string())?;
                    }
                    if handle_stream_event(&ev, cli.json) && sent {
                        break;
                    }
                }
            }
        }
        Commands::Cancel { session_id } => {
            let client = load_client(cli.auth_file)?;
            print_value(
                &client
                    .cancel(&session_id)
                    .await
                    .map_err(|e| e.to_string())?,
            );
        }
        Commands::Models => {
            let client = load_client(cli.auth_file)?;
            print_value(&client.model_catalog().await.map_err(|e| e.to_string())?);
        }
        Commands::UseModel {
            session_id,
            provider,
            model,
            effort,
        } => {
            let client = load_client(cli.auth_file)?;
            print_value(
                &client
                    .select_model(&session_id, &provider, &model, effort.as_deref())
                    .await
                    .map_err(|e| e.to_string())?,
            );
        }
        Commands::Providers => {
            let client = load_client(cli.auth_file)?;
            print_value(&client.list_providers().await.map_err(|e| e.to_string())?);
        }
        Commands::Rpc { endpoint, args } => {
            let client = load_client(cli.auth_file)?;
            let parsed_args: Value =
                serde_json::from_str(&args).map_err(|e| format!("invalid --args JSON: {e}"))?;
            print_value(
                &client
                    .rpc(&endpoint, parsed_args)
                    .await
                    .map_err(|e| e.to_string())?,
            );
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Err(err) = run(cli).await {
        eprintln!("error: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_end_stops_stream() {
        let delta = FollowEvent::AssistantStream(json!({
            "type": "chunk",
            "chunk": { "type": "text-delta", "text": "hi" }
        }));
        assert!(!handle_stream_event(&delta, false));

        let end = FollowEvent::LogEvent(json!({ "type": "turn/end", "seq": 1 }));
        assert!(handle_stream_event(&end, false));
    }
}
