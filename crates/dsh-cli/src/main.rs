use clap::{Parser, Subcommand, ValueEnum};
use dsh_client::mux::{ApprovalRequest, FollowEvent, HostEventKind, UserQuestionRequest};
use dsh_client::{AuthSession, DshClient, DshLaunchUrl};
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use tokio::io::{AsyncBufReadExt, BufReader};

#[derive(Parser)]
#[command(
    name = "dsh-cli",
    version,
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
    /// Interactive REPL chat session with live streaming and approval prompts
    Repl {
        session_id: String,
        /// Auto-approve tool requests (non-interactive / unattended)
        #[arg(long)]
        auto_approve: bool,
    },
    /// Send a prompt to a session
    Chat {
        session_id: String,
        prompt: String,
        #[arg(long, value_enum, default_value_t = PromptMode::Queue)]
        mode: PromptMode,
        /// Attach uploaded file receipt ID(s)
        #[arg(long = "file")]
        file_receipts: Vec<String>,
        /// Stream live response over `/api/remote.mux` until the turn ends
        #[arg(long)]
        stream: bool,
        /// Auto-approve tool requests while streaming
        #[arg(long)]
        auto_approve: bool,
    },
    /// Run a single prompt headless (reuses latest active session or creates one)
    Run {
        prompt: String,
        #[arg(long)]
        session_id: Option<String>,
        /// Working directory when creating a new session
        #[arg(long)]
        cwd: Option<String>,
        /// Attach uploaded file receipt ID(s)
        #[arg(long = "file")]
        file_receipts: Vec<String>,
        /// Auto-approve tool requests while streaming
        #[arg(long)]
        auto_approve: bool,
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
    /// Manage workspaces and browse host directories
    Workspaces {
        #[command(subcommand)]
        action: WorkspaceAction,
    },
    /// Inspect or update host credentials (`$DSH_HOME/.credentials.yaml`)
    Credentials {
        #[command(subcommand)]
        action: CredentialAction,
    },
    /// Upload a local file to a session for prompting
    Upload {
        session_id: String,
        path: PathBuf,
        #[arg(long)]
        name: Option<String>,
    },
    /// Offline media header and network safety helpers
    Media {
        #[command(subcommand)]
        action: MediaAction,
    },
    /// Call any Typert Remote RPC endpoint (`POST /api/<endpoint>`)
    Rpc {
        endpoint: String,
        #[arg(long, default_value = "{}")]
        args: String,
    },
}

#[derive(Subcommand)]
enum WorkspaceAction {
    /// Create or register a workspace directory on the Host
    Create { path: String },
    /// List a directory on the Host (`directoryPicker/list`)
    Ls { path: Option<String> },
}

#[derive(Subcommand)]
enum CredentialAction {
    /// Describe credential status (never returns secret values)
    Describe {
        #[arg(default_value = "DEEPSEEK_API_KEY")]
        refs: Vec<String>,
    },
    /// Store a provider API key on the Host
    Set {
        api_key: String,
        #[arg(long = "ref", default_value = "DEEPSEEK_API_KEY")]
        ref_name: String,
    },
    /// Remove a stored provider API key on the Host
    Unset {
        #[arg(long = "ref", default_value = "DEEPSEEK_API_KEY")]
        ref_name: String,
    },
}

#[derive(Subcommand)]
enum MediaAction {
    /// Parse a generation-message header (`〔生成图像/视频 ...〕\nprompt`)
    ParseHeader { text: String },
    /// Check whether an IP address is public and routable
    CheckIp { address: String },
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
        FollowEvent::HostEvent(kind) => {
            if raw_json {
                match kind {
                    HostEventKind::Approval(a) => println!(
                        "{}",
                        json!({"type": "approval/request", "eventId": a.event_id, "toolName": a.tool_name, "reason": a.reason})
                    ),
                    HostEventKind::UserQuestion(q) => println!(
                        "{}",
                        json!({"type": "user-questions/request", "eventId": q.event_id, "raw": q.raw})
                    ),
                    HostEventKind::Cancelled { event_id } => {
                        println!("{}", json!({"type": "cancel", "eventId": event_id}));
                    }
                    HostEventKind::Emit { event, args } => {
                        println!("{}", json!({"type": "emit", "event": event, "args": args}));
                    }
                    HostEventKind::Unknown(v) => println!("{v}"),
                }
            }
        }
        FollowEvent::Other(v) => {
            if raw_json {
                println!("{v}");
            }
        }
    }
    false
}

async fn prompt_approval_decision(
    req: &ApprovalRequest,
    auto_approve: bool,
    lines: &mut tokio::io::Lines<BufReader<tokio::io::Stdin>>,
) -> &'static str {
    if auto_approve {
        eprintln!("\n[auto-approved tool `{}`: {}]", req.tool_name, req.reason);
        return "allowed-once";
    }
    eprint!(
        "\n[approval required] tool `{}`: {}\nAllow once? [y=allow-once / n=reject / p=pass]: ",
        req.tool_name, req.reason
    );
    let _ = std::io::stderr().flush();
    match lines.next_line().await {
        Ok(Some(ans)) => match ans.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" | "a" | "allow" => "allowed-once",
            "p" | "pass" | "next" => "next",
            _ => "rejected",
        },
        _ => "next",
    }
}

async fn prompt_user_questions(
    req: &UserQuestionRequest,
    lines: &mut tokio::io::Lines<BufReader<tokio::io::Stdin>>,
) -> Value {
    let mut answers = Vec::new();
    for q in &req.questions {
        eprintln!("\n[question] {}", q.question);
        for (idx, opt) in q.options.iter().enumerate() {
            eprintln!("  {}. {}", idx + 1, opt);
        }
        eprint!("Answer (number or custom text): ");
        let _ = std::io::stderr().flush();
        let line = lines.next_line().await.ok().flatten().unwrap_or_default();
        let trimmed = line.trim();
        if let Ok(num) = trimmed.parse::<usize>()
            && let Some(label) = q.options.get(num.saturating_sub(1))
            && num >= 1
        {
            answers.push(json!({ "id": q.id, "selected": [label] }));
        } else {
            answers.push(json!({ "id": q.id, "selected": [], "custom": trimmed }));
        }
    }
    Value::Array(answers)
}

async fn handle_host_interaction(
    client: &DshClient,
    client_id: &str,
    session_id: &str,
    kind: &HostEventKind,
    auto_approve: bool,
    lines: &mut tokio::io::Lines<BufReader<tokio::io::Stdin>>,
) {
    if client_id.is_empty() {
        return;
    }
    match kind {
        HostEventKind::Approval(req) if req.session_id == session_id => {
            let decision = prompt_approval_decision(req, auto_approve, lines).await;
            if let Err(e) = client
                .respond_approval(client_id, &req.event_id, decision)
                .await
            {
                eprintln!("[failed to send approval: {e}]");
            }
        }
        HostEventKind::UserQuestion(req) if req.session_id == session_id => {
            let ans = prompt_user_questions(req, lines).await;
            if let Err(e) = client.answer_question(client_id, &req.event_id, ans).await {
                eprintln!("[failed to answer question: {e}]");
            }
        }
        _ => {}
    }
}

async fn run_repl(client: DshClient, session_id: String, auto_approve: bool) -> Result<(), String> {
    let mut rx = client
        .follow(&session_id)
        .await
        .map_err(|e| e.to_string())?;
    let mut stdin_lines = BufReader::new(tokio::io::stdin()).lines();
    let mut client_id = String::new();
    let mut busy = false;

    println!("Connected to session `{session_id}`. Type a message or /help, /cancel, /quit.");
    loop {
        if !busy {
            print!("> ");
            let _ = std::io::stdout().flush();
        }
        tokio::select! {
            maybe_ev = rx.recv() => {
                let Some(item) = maybe_ev else {
                    println!("\n[stream closed]");
                    break;
                };
                let ev = item.map_err(|e| e.to_string())?;
                if let FollowEvent::Ready { client_id: cid } = &ev {
                    client_id = cid.clone();
                }
                if let FollowEvent::HostEvent(kind) = &ev {
                    handle_host_interaction(&client, &client_id, &session_id, kind, auto_approve, &mut stdin_lines).await;
                }
                if handle_stream_event(&ev, false) {
                    busy = false;
                }
            }
            maybe_line = stdin_lines.next_line(), if !busy => {
                let Ok(Some(line)) = maybe_line else { break };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match trimmed {
                    "/quit" | "/exit" => break,
                    "/help" => println!("Commands: /cancel, /history, /models, /cmd <slash>, /quit"),
                    "/cancel" => {
                        if let Err(e) = client.cancel(&session_id).await {
                            eprintln!("error: {e}");
                        }
                    }
                    "/history" => match client.history(&session_id, 1_000_000, None, Some(20)).await {
                        Ok(v) => print_value(&v),
                        Err(e) => eprintln!("error: {e}"),
                    },
                    "/models" => match client.model_catalog().await {
                        Ok(v) => print_value(&v),
                        Err(e) => eprintln!("error: {e}"),
                    },
                    _ if trimmed.starts_with("/cmd ") => {
                        let cmd_line = trimmed.trim_start_matches("/cmd ").trim();
                        match client.execute_command(&session_id, cmd_line).await {
                            Ok(v) => print_value(&v),
                            Err(e) => eprintln!("error: {e}"),
                        }
                    }
                    _ => {
                        if let Err(e) = client.prompt(&session_id, trimmed, "queue").await {
                            eprintln!("error: {e}");
                        } else {
                            busy = true;
                        }
                    }
                }
            }
        }
    }
    Ok(())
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
        Commands::Repl {
            session_id,
            auto_approve,
        } => {
            let client = load_client(cli.auth_file)?;
            run_repl(client, session_id, auto_approve).await?;
        }
        Commands::Chat {
            session_id,
            prompt,
            mode,
            file_receipts,
            stream,
            auto_approve,
        } => {
            let client = load_client(cli.auth_file)?;
            if !stream {
                let req_id = client
                    .prompt_with_files(&session_id, &prompt, mode.as_wire(), &file_receipts)
                    .await
                    .map_err(|e| e.to_string())?;
                print_value(&json!({ "requestId": req_id, "sessionId": session_id }));
            } else {
                stream_prompt(
                    &client,
                    &session_id,
                    &prompt,
                    mode.as_wire(),
                    &file_receipts,
                    auto_approve,
                    cli.json,
                )
                .await?;
            }
        }
        Commands::Run {
            prompt,
            session_id,
            cwd,
            file_receipts,
            auto_approve,
        } => {
            let client = load_client(cli.auth_file)?;
            let sid = resolve_run_session(&client, session_id, cwd).await?;
            stream_prompt(
                &client,
                &sid,
                &prompt,
                "queue",
                &file_receipts,
                auto_approve,
                cli.json,
            )
            .await?;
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
        Commands::Workspaces { action } => {
            let client = load_client(cli.auth_file)?;
            match action {
                WorkspaceAction::Create { path } => {
                    print_value(
                        &client
                            .create_workspace(&path)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
                WorkspaceAction::Ls { path } => {
                    print_value(
                        &client
                            .list_directory(path.as_deref())
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
            }
        }
        Commands::Credentials { action } => {
            let client = load_client(cli.auth_file)?;
            match action {
                CredentialAction::Describe { refs } => {
                    print_value(
                        &client
                            .describe_credentials(&refs)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
                CredentialAction::Set { api_key, ref_name } => {
                    print_value(
                        &client
                            .set_credential(&ref_name, &api_key)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
                CredentialAction::Unset { ref_name } => {
                    print_value(
                        &client
                            .unset_credential(&ref_name)
                            .await
                            .map_err(|e| e.to_string())?,
                    );
                }
            }
        }
        Commands::Upload {
            session_id,
            path,
            name,
        } => {
            let bytes = std::fs::read(&path)
                .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            let fallback_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .map(str::to_string);
            let file_name = name.or(fallback_name);
            let client = load_client(cli.auth_file)?;
            print_value(
                &client
                    .upload_file(&session_id, &bytes, file_name.as_deref())
                    .await
                    .map_err(|e| e.to_string())?,
            );
        }
        Commands::Media { action } => match action {
            MediaAction::ParseHeader { text } => {
                let parsed = dsh_client::media::parse_generation_message(&text)?;
                print_value(&json!({ "header": parsed }));
            }
            MediaAction::CheckIp { address } => {
                let public = dsh_client::media::is_public_address(&address);
                print_value(&json!({ "address": address, "public": public }));
            }
        },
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

async fn stream_prompt(
    client: &DshClient,
    session_id: &str,
    prompt: &str,
    mode: &str,
    file_receipts: &[String],
    auto_approve: bool,
    raw_json: bool,
) -> Result<(), String> {
    let mut rx = client.follow(session_id).await.map_err(|e| e.to_string())?;
    let mut stdin_lines = BufReader::new(tokio::io::stdin()).lines();
    let mut client_id = String::new();
    let mut sent = false;
    while let Some(item) = rx.recv().await {
        let ev = item.map_err(|e| e.to_string())?;
        if let FollowEvent::Ready { client_id: cid } = &ev {
            client_id = cid.clone();
        }
        if let FollowEvent::HostEvent(kind) = &ev {
            handle_host_interaction(
                client,
                &client_id,
                session_id,
                kind,
                auto_approve,
                &mut stdin_lines,
            )
            .await;
        }
        if !sent && matches!(ev, FollowEvent::Snapshot(_)) {
            sent = true;
            client
                .prompt_with_files(session_id, prompt, mode, file_receipts)
                .await
                .map_err(|e| e.to_string())?;
        }
        if handle_stream_event(&ev, raw_json) && sent {
            break;
        }
    }
    Ok(())
}

fn pick_active_session_id(list: &Value) -> Option<String> {
    list.get("items")
        .and_then(Value::as_array)?
        .iter()
        .filter(|item| item.get("archived").and_then(Value::as_bool) != Some(true))
        .find_map(|item| {
            item.get("id")
                .or_else(|| item.get("sessionId"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        })
}

fn extract_created_session_id(created: &Value) -> Option<String> {
    created
        .get("session")
        .and_then(|s| s.get("id").or_else(|| s.get("sessionId")))
        .or_else(|| created.get("id"))
        .or_else(|| created.get("sessionId"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

async fn resolve_run_session(
    client: &DshClient,
    session_id: Option<String>,
    cwd: Option<String>,
) -> Result<String, String> {
    if let Some(id) = session_id {
        return Ok(id);
    }
    let list = client.list_sessions().await.map_err(|e| e.to_string())?;
    if let Some(id) = pick_active_session_id(&list) {
        return Ok(id);
    }
    let created = client
        .create_session(cwd.as_deref(), None, None)
        .await
        .map_err(|e| e.to_string())?;
    extract_created_session_id(&created)
        .ok_or_else(|| format!("session/create returned no session id: {created}"))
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

    #[test]
    fn resolves_active_or_created_session_ids() {
        let list = json!({
            "items": [
                { "id": "old-archived", "archived": true },
                { "id": "active-1", "archived": false }
            ]
        });
        assert_eq!(pick_active_session_id(&list).as_deref(), Some("active-1"));

        let created = json!({ "session": { "id": "new-9" } });
        assert_eq!(
            extract_created_session_id(&created).as_deref(),
            Some("new-9")
        );
    }
}
