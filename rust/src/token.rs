use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::Mutex;

use crate::token_store::TokenStore;

pub const REFRESH_TOKEN_DELTA: i64 = 6000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub expires_in: i64,
    pub token_type: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default = "now_secs")]
    pub last_updated: f64,
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or_default()
}

#[derive(Debug, Error)]
pub enum TokenError {
    #[error("twitch token request failed with status {0}")]
    Status(u16),
    #[error("twitch token request retries exhausted")]
    RetriesExhausted,
}

pub trait TokenRefresher: Send + Sync {
    fn client_id(&self) -> &str;
    fn refresh_token(
        &self,
        token: &TokenResponse,
    ) -> impl std::future::Future<Output = Result<TokenResponse, TokenError>> + Send;
}

pub struct TokenManager<R: TokenRefresher> {
    store: TokenStore,
    refresher: R,
    token: Mutex<Option<TokenResponse>>,
}

impl<R: TokenRefresher> TokenManager<R> {
    pub fn new(store: TokenStore, refresher: R) -> Self {
        Self {
            store,
            refresher,
            token: Mutex::new(None),
        }
    }

    pub fn client_id(&self) -> &str {
        self.refresher.client_id()
    }

    pub async fn load_real_token(&mut self) -> Result<()> {
        let token = self.store.load().await?;
        if let Ok(mut guard) = self.token.try_lock() {
            *guard = token;
        }
        Ok(())
    }

    pub async fn save_real_token(&self) -> Result<()> {
        let guard = self.token.try_lock();
        match guard {
            Ok(g) => {
                if let Some(t) = g.as_ref() {
                    self.store.save(t).await?;
                }
                Ok(())
            }
            Err(_) => Err(anyhow!("token lock is busy")),
        }
    }

    pub async fn refresh_token(&self) -> Result<()> {
        let mut guard = self.token.lock().await;
        let current = guard
            .as_ref()
            .ok_or_else(|| anyhow!("token is not set"))?
            .clone();
        let fresh = self
            .refresher
            .refresh_token(&current)
            .await
            .map_err(|e| anyhow!(e))?;
        self.store.save(&fresh).await?;
        *guard = Some(fresh);
        Ok(())
    }

    pub async fn get_access_token(&self) -> Result<String> {
        let mut guard = self.token.lock().await;
        let current = guard
            .as_ref()
            .ok_or_else(|| anyhow!("token is not set"))?
            .clone();
        if current.last_updated + current.expires_in as f64 - now_secs()
            < REFRESH_TOKEN_DELTA as f64
        {
            let fresh = self
                .refresher
                .refresh_token(&current)
                .await
                .map_err(|e| anyhow!(e))?;
            self.store.save(&fresh).await?;
            let access = fresh.access_token.clone();
            *guard = Some(fresh);
            return Ok(access);
        }
        Ok(current.access_token)
    }

    pub fn current(&self) -> Option<TokenResponse> {
        self.token.try_lock().ok().and_then(|g| g.clone())
    }
}

pub type SharedTokenManager<R> = Arc<TokenManager<R>>;
