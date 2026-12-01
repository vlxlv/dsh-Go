use clap::{Parser, Subcommand, ValueEnum};
use dsh_client::{AuthSession, DshClient, DshLaunchUrl};
use serde_json::{Value, json};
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

    /// Emit raw JSON responses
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
    /// Send a prompt to a session
    Chat {
        session_id: String,
        prompt: String,
        #[arg(long, value_enum, default_value_t = PromptMode::Queue)]
        mode: PromptMode,
    },
    /// Cancel an active turn in a session
    Cancel { session_id: String },
    /// List available models
    Models,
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
        title: Option<String>,
    },
    /// Rename a session
    Rename { session_id: String, title: String },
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
                .get("sessions")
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
            let out = match action {
                SessionAction::List => client.list_sessions().await,
                SessionAction::Create { cwd, title } => {
                    client
                        .create_session(cwd.as_deref(), title.as_deref())
                        .await
                }
                SessionAction::Rename { session_id, title } => {
                    client.rename_session(&session_id, &title).await
                }
            }
            .map_err(|e| e.to_string())?;
            print_value(&out);
        }
        Commands::Chat {
            session_id,
            prompt,
            mode,
        } => {
            let client = load_client(cli.auth_file)?;
            let out = client
                .prompt(&session_id, &prompt, mode.as_wire())
                .await
                .map_err(|e| e.to_string())?;
            print_value(&out);
        }
        Commands::Cancel { session_id } => {
            let client = load_client(cli.auth_file)?;
            let out = client
                .cancel(&session_id)
                .await
                .map_err(|e| e.to_string())?;
            print_value(&out);
        }
        Commands::Models => {
            let client = load_client(cli.auth_file)?;
            let out = client.model_catalog().await.map_err(|e| e.to_string())?;
            print_value(&out);
        }
        Commands::Providers => {
            let client = load_client(cli.auth_file)?;
            let out = client.list_providers().await.map_err(|e| e.to_string())?;
            print_value(&out);
        }
        Commands::Rpc { endpoint, args } => {
            let client = load_client(cli.auth_file)?;
            let parsed_args: Value =
                serde_json::from_str(&args).map_err(|e| format!("invalid --args JSON: {e}"))?;
            let out = client
                .rpc(&endpoint, parsed_args)
                .await
                .map_err(|e| e.to_string())?;
            print_value(&out);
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
