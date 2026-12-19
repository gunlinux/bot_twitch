use std::path::PathBuf;

use bot_twitch::config::{database_url_from_env, Config};
use bot_twitch::{getter, sender, worker};

fn init_tracing() {
    let raw = std::env::var("LOG_LEVEL").unwrap_or_else(|_| "debug".into());
    let filter = if raw.is_empty() || raw.chars().all(|c| c.is_ascii_digit()) {
        "debug".to_string()
    } else {
        raw
    };
    // Query parameters can include OAuth tokens; keep driver logs quiet unless asked.
    let filter = if filter.contains("tokio_postgres") {
        filter
    } else {
        format!("{filter},tokio_postgres=warn")
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .try_init();
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let usage = "usage: bot_twitch <getter|sender|worker|import-tokens [TOKEN_FILE] [CHANNEL_TOKEN_FILE]|import-commands [COMMAND_DIR]|migrate-sqlite [SQLITE_PATH]>";
    let Some(cmd) = std::env::args().nth(1) else {
        eprintln!("{usage}");
        std::process::exit(2);
    };
    if !matches!(
        cmd.as_str(),
        "getter" | "sender" | "worker" | "import-tokens" | "import-commands" | "migrate-sqlite"
    ) {
        eprintln!("{usage}");
        std::process::exit(2);
    }
    init_tracing();
    if cmd == "migrate-sqlite" {
        let sqlite_path = std::env::args()
            .nth(2)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/data/bot_twitch.db"));
        let database_url = database_url_from_env();
        match bot_twitch::migrate::migrate_sqlite_to_postgres(&sqlite_path, &database_url).await {
            Ok(stats) => println!(
                "migrated {} from {}: commands={}, tokens={}",
                stats.commands + stats.tokens,
                sqlite_path.display(),
                stats.commands,
                stats.tokens
            ),
            Err(e) => {
                eprintln!("migrate-sqlite failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if cmd == "import-commands" {
        let database_url = database_url_from_env();
        let command_dir = std::env::args()
            .nth(2)
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var("COMMAND_DIR").unwrap_or_else(|_| "./commands/".into()))
            });
        let result = match bot_twitch::db::open(&database_url).await {
            Ok(conn) => bot_twitch::commands::import_markdown(&conn, &command_dir).await,
            Err(e) => Err(anyhow::Error::from(e)),
        };
        match result {
            Ok(count) => println!(
                "commands imported into DATABASE_URL: {} from {}",
                count,
                command_dir.display()
            ),
            Err(e) => {
                eprintln!("import-commands failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if cmd == "import-tokens" {
        let database_url = database_url_from_env();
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
        match bot_twitch::token_store::import_token_files(&database_url, &bot_file, &channel_file)
            .await
        {
            Ok(out) => {
                println!(
                    "tokens imported into DATABASE_URL: bot={}, channel={}",
                    out.bot, out.channel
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
