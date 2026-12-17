use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub nats_url: String,
    pub client_id: String,
    pub client_secret: String,
    pub owner_id: String,
    pub bot_id: String,
    pub command_dir: PathBuf,
    pub db_path: PathBuf,
    pub db_path_raw_env: Option<String>,
    pub sentry_dsn: Option<String>,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("NATS_URL is not configured — set it in .env or environment")]
    MissingNatsUrl,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let nats_url = std::env::var("NATS_URL")
            .ok()
            .filter(|v| !v.is_empty())
            .ok_or(ConfigError::MissingNatsUrl)?;
        let db_path_raw_env = std::env::var("DB_PATH").ok().filter(|v| !v.is_empty());
        let db_path = db_path_raw_env
            .clone()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/data/bot_twitch.db"));
        let sentry_dsn = std::env::var("SENTRY_DSN").ok().filter(|v| !v.is_empty());
        Ok(Self {
            nats_url,
            client_id: std::env::var("RECLIENT_ID").unwrap_or_default(),
            client_secret: std::env::var("RECLIENT_SECRET").unwrap_or_default(),
            owner_id: std::env::var("REOWNER_ID").unwrap_or_default(),
            bot_id: std::env::var("REBOT_ID").unwrap_or_default(),
            command_dir: PathBuf::from(
                std::env::var("COMMAND_DIR").unwrap_or_else(|_| "./commands/".to_string()),
            ),
            db_path,
            db_path_raw_env,
            sentry_dsn,
        })
    }
}
