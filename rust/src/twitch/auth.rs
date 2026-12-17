use std::time::{SystemTime, UNIX_EPOCH};

use reqwest::Client;
use serde_json::Value;

use crate::token::{TokenError, TokenRefresher, TokenResponse};

pub const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
pub const TWITCH_AUTH_URL: &str = "https://id.twitch.tv/oauth2/authorize";
pub const REDIRECT_URI: &str = "https://gunlinux.ru/callback";

pub const SCOPES: &[&str] = &[
    "channel:bot",
    "channel:read:redemptions",
    "user:bot",
    "user:read:chat",
    "moderator:read:followers",
    "channel:read:subscriptions",
    "user:write:chat",
];

#[derive(Clone)]
pub struct TwitchAuth {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    token_url: String,
    http: Client,
}

impl TwitchAuth {
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            redirect_uri: REDIRECT_URI.to_string(),
            token_url: TOKEN_URL.to_string(),
            http: Client::new(),
        }
    }

    pub fn with_token_url(mut self, url: impl Into<String>) -> Self {
        self.token_url = url.into();
        self
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    fn scope_string() -> String {
        SCOPES.join(" ")
    }

    pub fn generate_code_url(&self) -> String {
        format!(
            "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}",
            TWITCH_AUTH_URL,
            urlencoding::encode(&self.client_id),
            urlencoding::encode(&self.redirect_uri),
            urlencoding::encode(&Self::scope_string()),
            "c3ab8aa609ea11e793ae92361f002671",
        )
    }

    async fn req_token(&self, params: &[(&str, String)]) -> Result<TokenResponse, TokenError> {
        let mut backoff = 1.0_f64;
        for attempt in 0..4 {
            let resp = self
                .http
                .post(&self.token_url)
                .query(params)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send()
                .await
                .map_err(|_| TokenError::RetriesExhausted)?;
            let status = resp.status().as_u16();
            if status == 200 {
                let body: Value = resp
                    .json()
                    .await
                    .map_err(|_| TokenError::RetriesExhausted)?;
                let mut token: TokenResponse =
                    serde_json::from_value(body).map_err(|_| TokenError::RetriesExhausted)?;
                token.last_updated = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs_f64())
                    .unwrap_or_default();
                return Ok(token);
            }
            if status == 429 {
                let retry_after = resp
                    .headers()
                    .get("Retry-After")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(backoff);
                tokio::time::sleep(std::time::Duration::from_secs_f64(retry_after.max(0.0))).await;
            } else if status >= 500 && attempt < 3 {
                tokio::time::sleep(std::time::Duration::from_secs_f64(backoff)).await;
                backoff = (backoff * 2.0).min(30.0);
            } else {
                return Err(TokenError::Status(status));
            }
        }
        Err(TokenError::RetriesExhausted)
    }

    pub async fn refresh_token(&self, token: &TokenResponse) -> Result<TokenResponse, TokenError> {
        let params = vec![
            ("grant_type", "refresh_token".to_string()),
            ("client_id", self.client_id.clone()),
            ("client_secret", self.client_secret.clone()),
            ("refresh_token", token.refresh_token.clone()),
            ("scope", Self::scope_string()),
            ("redirect_uri", self.redirect_uri.clone()),
        ];
        self.req_token(&params).await
    }

    pub async fn get_token_from_code(&self, code: &str) -> Result<TokenResponse, TokenError> {
        let params = vec![
            ("client_id", self.client_id.clone()),
            ("code", code.to_string()),
            ("client_secret", self.client_secret.clone()),
            ("grant_type", "authorization_code".to_string()),
            ("scope", Self::scope_string()),
            ("redirect_uri", self.redirect_uri.clone()),
        ];
        self.req_token(&params).await
    }
}

impl TokenRefresher for TwitchAuth {
    fn client_id(&self) -> &str {
        &self.client_id
    }

    async fn refresh_token(&self, token: &TokenResponse) -> Result<TokenResponse, TokenError> {
        TwitchAuth::refresh_token(self, token).await
    }
}
