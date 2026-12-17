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
        eprintln!("usage: bot_twitch <getter|sender|worker>");
        std::process::exit(2);
    };
    if !matches!(cmd.as_str(), "getter" | "sender" | "worker") {
        eprintln!("usage: bot_twitch <getter|sender|worker>");
        std::process::exit(2);
    }
    init_tracing();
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
