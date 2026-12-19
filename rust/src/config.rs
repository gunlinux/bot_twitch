use std::path::PathBuf;

use thiserror::Error;

pub const DEFAULT_DATABASE_URL: &str = "postgresql://postgres:postgres@localhost:5432/bot_twitch";

pub fn database_url_from_env() -> String {
    std::env::var("DATABASE_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_DATABASE_URL.to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub nats_url: String,
    pub client_id: String,
    pub client_secret: String,
    pub owner_id: String,
    pub bot_id: String,
    pub command_dir: PathBuf,
    pub database_url: String,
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
            database_url: database_url_from_env(),
            sentry_dsn,
        })
    }
}
