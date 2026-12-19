use std::sync::Mutex;

use bot_twitch::config::{Config, DEFAULT_DATABASE_URL};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn set_env() {
    std::env::set_var("NATS_URL", "nats://127.0.0.1:4222");
    std::env::set_var(
        "DATABASE_URL",
        "postgresql://bot_twitch:secret@127.0.0.1:5433/bot_twitch",
    );
    std::env::set_var("RECLIENT_ID", "cid");
    std::env::set_var("RECLIENT_SECRET", "secret");
    std::env::set_var("REOWNER_ID", "owner");
    std::env::set_var("REBOT_ID", "bot");
    std::env::set_var("COMMAND_DIR", "./commands/");
    std::env::remove_var("SENTRY_DSN");
}

#[test]
fn config_from_env_reads_values() {
    let _guard = ENV_LOCK.lock().unwrap();
    set_env();
    let cfg = Config::from_env().unwrap();
    assert_eq!(cfg.nats_url, "nats://127.0.0.1:4222");
    assert_eq!(
        cfg.database_url,
        "postgresql://bot_twitch:secret@127.0.0.1:5433/bot_twitch"
    );
    assert_eq!(cfg.client_id, "cid");
    assert_eq!(cfg.client_secret, "secret");
    assert_eq!(cfg.owner_id, "owner");
    assert_eq!(cfg.bot_id, "bot");
    assert_eq!(cfg.command_dir, std::path::PathBuf::from("./commands/"));
    assert_eq!(cfg.sentry_dsn, None);
}

#[test]
fn config_from_env_requires_nats_url() {
    let _guard = ENV_LOCK.lock().unwrap();
    set_env();
    std::env::remove_var("NATS_URL");
    let err = Config::from_env().unwrap_err();
    assert!(err.to_string().contains("NATS_URL"));
}

#[test]
fn config_defaults_database_url() {
    let _guard = ENV_LOCK.lock().unwrap();
    set_env();
    std::env::remove_var("DATABASE_URL");
    let cfg = Config::from_env().unwrap();
    assert_eq!(cfg.database_url, DEFAULT_DATABASE_URL);
}
