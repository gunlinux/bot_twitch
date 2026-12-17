use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};

use crate::token::TokenResponse;

#[derive(Clone)]
pub struct TokenStore {
    conn: Arc<Mutex<Connection>>,
    name: &'static str,
}

impl TokenStore {
    pub fn new(conn: Arc<Mutex<Connection>>, name: &'static str) -> Self {
        Self { conn, name }
    }

    pub fn load(&self) -> Result<Option<TokenResponse>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| anyhow::anyhow!("db lock poisoned: {e}"))?;
        let row = conn
            .query_row(
                "SELECT access_token, expires_in, token_type, refresh_token, last_updated \
                 FROM tokens WHERE name = ?1",
                params![self.name],
                |r| {
                    Ok(TokenResponse {
                        access_token: r.get(0)?,
                        expires_in: r.get(1)?,
                        token_type: r.get(2)?,
                        refresh_token: r.get(3)?,
                        last_updated: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn save(&self, token: &TokenResponse) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| anyhow::anyhow!("db lock poisoned: {e}"))?;
        conn.execute(
            "INSERT INTO tokens(name, access_token, refresh_token, expires_in, token_type, last_updated) \
             VALUES(?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT(name) DO UPDATE SET \
               access_token=excluded.access_token, refresh_token=excluded.refresh_token, \
               expires_in=excluded.expires_in, token_type=excluded.token_type, \
               last_updated=excluded.last_updated",
            params![
                self.name,
                token.access_token,
                token.refresh_token,
                token.expires_in,
                token.token_type,
                token.last_updated
            ],
        )?;
        Ok(())
    }

    pub fn import_json_if_absent(&self, path: &Path) -> Result<()> {
        if self.load()?.is_some() || !path.exists() {
            return Ok(());
        }
        let raw = std::fs::read_to_string(path)?;
        let token: TokenResponse = serde_json::from_str(&raw)?;
        self.save(&token)
    }
}
