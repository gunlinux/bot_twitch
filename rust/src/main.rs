use std::path::PathBuf;

use bot_twitch::{config::Config, getter, sender, worker};

fn init_tracing() {
    let raw = std::env::var("LOG_LEVEL").unwrap_or_else(|_| "debug".into());
    let filter = if raw.is_empty() || raw.chars().all(|c| c.is_ascii_digit()) {
        "debug"
    } else {
        raw.as_str()
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .try_init();
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let Some(cmd) = std::env::args().nth(1) else {
        eprintln!("usage: bot_twitch <getter|sender|worker|import-tokens [TOKEN_FILE] [CHANNEL_TOKEN_FILE]>");
        std::process::exit(2);
    };
    if !matches!(
        cmd.as_str(),
        "getter" | "sender" | "worker" | "import-tokens"
    ) {
        eprintln!("usage: bot_twitch <getter|sender|worker|import-tokens [TOKEN_FILE] [CHANNEL_TOKEN_FILE]>");
        std::process::exit(2);
    }
    init_tracing();
    if cmd == "import-tokens" {
        let db_path = std::env::var("DB_PATH")
            .ok()
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/data/bot_twitch.db"));
        let bot_file = std::env::args()
            .nth(2)
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var("TOKEN_FILE").unwrap_or_else(|_| "tokens.json".into()))
            });
        let channel_file = std::env::args()
            .nth(3)
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(
                    std::env::var("CHANNEL_TOKEN_FILE")
                        .unwrap_or_else(|_| "channels_tokens.json".into()),
                )
            });
        match bot_twitch::token_store::import_token_files(&db_path, &bot_file, &channel_file) {
            Ok(out) => {
                println!(
                    "tokens imported into {}: bot={}, channel={}",
                    db_path.display(),
                    out.bot,
                    out.channel
                );
            }
            Err(e) => {
                eprintln!("import-tokens failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let cfg = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config error: {e}");
            std::process::exit(1);
        }
    };
    let result = match cmd.as_str() {
        "getter" => getter::run(cfg).await,
        "sender" => sender::run(cfg).await,
        "worker" => worker::run(cfg).await,
        _ => unreachable!(),
    };
    if let Err(e) = result {
        eprintln!("{cmd} failed: {e}");
        std::process::exit(1);
    }
}
