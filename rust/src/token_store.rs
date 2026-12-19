use std::path::Path;

use anyhow::Result;

use crate::db::{self, DbClient};
use crate::token::TokenResponse;

#[derive(Clone)]
pub struct TokenStore {
    conn: DbClient,
    name: &'static str,
}

impl TokenStore {
    pub fn new(conn: DbClient, name: &'static str) -> Self {
        Self { conn, name }
    }

    pub async fn load(&self) -> Result<Option<TokenResponse>> {
        let row = self
            .conn
            .query_opt(
                "SELECT access_token, expires_in, token_type, refresh_token, last_updated \
                 FROM tokens WHERE name = $1",
                &[&self.name],
            )
            .await?;
        Ok(row.map(|r| TokenResponse {
            access_token: r.get(0),
            expires_in: r.get(1),
            token_type: r.get(2),
            refresh_token: r.get(3),
            last_updated: r.get(4),
        }))
    }

    pub async fn save(&self, token: &TokenResponse) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO tokens(name, access_token, refresh_token, expires_in, token_type, last_updated) \
                 VALUES($1, $2, $3, $4, $5, $6) \
                 ON CONFLICT(name) DO UPDATE SET \
                   access_token=EXCLUDED.access_token, refresh_token=EXCLUDED.refresh_token, \
                   expires_in=EXCLUDED.expires_in, token_type=EXCLUDED.token_type, \
                   last_updated=EXCLUDED.last_updated",
                &[
                    &self.name,
                    &token.access_token,
                    &token.refresh_token,
                    &token.expires_in,
                    &token.token_type,
                    &token.last_updated,
                ],
            )
            .await?;
        Ok(())
    }

    pub async fn import_json_if_absent(&self, path: &Path) -> Result<()> {
        if self.load().await?.is_some() || !path.exists() {
            return Ok(());
        }
        self.import_json(path).await?;
        Ok(())
    }

    /// Parse an old JSON token file and upsert it into PostgreSQL (overwrites existing row).
    /// Returns false when the file does not exist.
    pub async fn import_json(&self, path: &Path) -> Result<bool> {
        if !path.exists() {
            return Ok(false);
        }
        let raw = std::fs::read_to_string(path)?;
        let token: TokenResponse = serde_json::from_str(&raw)?;
        self.save(&token).await?;
        Ok(true)
    }
}

pub struct ImportOutcome {
    pub bot: bool,
    pub channel: bool,
}

pub async fn import_token_files(
    database_url: &str,
    bot_file: &Path,
    channel_file: &Path,
) -> Result<ImportOutcome> {
    let conn = db::open(database_url).await?;
    let bot = TokenStore::new(conn.clone(), "bot")
        .import_json(bot_file)
        .await?;
    let channel = TokenStore::new(conn, "channel")
        .import_json(channel_file)
        .await?;
    Ok(ImportOutcome { bot, channel })
}
