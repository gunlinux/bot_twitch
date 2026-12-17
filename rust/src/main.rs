use bot_twitch::config::Config;

fn main() {
    dotenvy::dotenv().ok();
    let Some(cmd) = std::env::args().nth(1) else {
        eprintln!("usage: bot_twitch <getter|sender|worker>");
        std::process::exit(2);
    };
    if !matches!(cmd.as_str(), "getter" | "sender" | "worker") {
        eprintln!("usage: bot_twitch <getter|sender|worker>");
        std::process::exit(2);
    }
    let _cfg = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config error: {e}");
            std::process::exit(1);
        }
    };
    eprintln!("{cmd} is not wired yet");
    std::process::exit(1);
}
