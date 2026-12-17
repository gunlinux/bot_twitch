use std::sync::Arc;

use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::{json, Value};
use thiserror::Error;

use crate::token::{TokenManager, TokenRefresher};

#[derive(Debug, Error)]
#[error("twitch chat message request failed")]
pub struct TwitchAccessError;

#[derive(Debug, Clone, PartialEq)]
pub struct Subscription {
    pub id: String,
    pub session_id: String,
}

pub struct TwitchApi<R: TokenRefresher + 'static> {
    http: Client,
    token_manager: Arc<TokenManager<R>>,
    api_base: String,
}

impl<R: TokenRefresher + 'static> TwitchApi<R> {
    pub fn new(token_manager: Arc<TokenManager<R>>, api_base: impl Into<String>) -> Result<Self> {
        Ok(Self {
            http: Client::new(),
            token_manager,
            api_base: api_base.into(),
        })
    }

    async fn headers(&self) -> Result<Vec<(String, String)>> {
        let token = self.token_manager.get_access_token().await?;
        Ok(vec![
            ("Authorization".into(), format!("Bearer {token}")),
            ("Client-Id".into(), self.token_manager.client_id().to_string()),
            ("Content-Type".into(), "application/json".into()),
        ])
    }

    async fn create_sub(&self, body: Value) -> Result<()> {
        let mut req = self
            .http
            .post(format!("{}/eventsub/subscriptions", self.api_base))
            .json(&body);
        for (k, v) in self.headers().await? {
            req = req.header(k, v);
        }
        let resp = req.send().await?;
        tracing::info!(
            "create_sub {} -> {}",
            body.get("type").and_then(|v| v.as_str()).unwrap_or("?"),
            resp.status()
        );
        if !resp.status().is_success() {
            return Err(anyhow!("eventsub subscription failed: {}", resp.status()));
        }
        Ok(())
    }

    pub async fn create_sub_chat_message(
        &self,
        session_id: &str,
        broadcaster_user_id: &str,
        user_id: &str,
    ) -> Result<()> {
        self.create_sub(json!({
            "type": "channel.chat.message",
            "version": "1",
            "condition": {
                "broadcaster_user_id": broadcaster_user_id,
                "user_id": user_id
            },
            "transport": {"method": "websocket", "session_id": session_id}
        }))
        .await
    }

    pub async fn create_sub_channel_chat_notification(
        &self,
        session_id: &str,
        broadcaster_user_id: &str,
        user_id: &str,
    ) -> Result<()> {
        self.create_sub(json!({
            "type": "channel.chat.notification",
            "version": "1",
            "condition": {
                "broadcaster_user_id": broadcaster_user_id,
                "user_id": user_id
            },
            "transport": {"method": "websocket", "session_id": session_id}
        }))
        .await
    }

    pub async fn create_sub_channel_raid(
        &self,
        session_id: &str,
        broadcaster_user_id: &str,
    ) -> Result<()> {
        self.create_sub(json!({
            "type": "channel.raid",
            "version": "1",
            "condition": {"to_broadcaster_user_id": broadcaster_user_id},
            "transport": {"method": "websocket", "session_id": session_id}
        }))
        .await
    }

    pub async fn create_sub_channel_subscribe(
        &self,
        session_id: &str,
        broadcaster_user_id: &str,
    ) -> Result<()> {
        self.create_sub(json!({
            "type": "channel.subscribe",
            "version": "1",
            "condition": {"broadcaster_user_id": broadcaster_user_id},
            "transport": {"method": "websocket", "session_id": session_id}
        }))
        .await
    }

    pub async fn create_sub_custom_reward_redemption_add(
        &self,
        session_id: &str,
        broadcaster_user_id: &str,
    ) -> Result<()> {
        self.create_sub(json!({
            "type": "channel.channel_points_custom_reward_redemption.add",
            "version": "1",
            "condition": {"broadcaster_user_id": broadcaster_user_id},
            "transport": {"method": "websocket", "session_id": session_id}
        }))
        .await
    }

    pub async fn create_sub_channel_follow(
        &self,
        session_id: &str,
        broadcaster_user_id: &str,
        user_id: &str,
    ) -> Result<()> {
        self.create_sub(json!({
            "type": "channel.follow",
            "version": "2",
            "condition": {
                "broadcaster_user_id": broadcaster_user_id,
                "moderator_user_id": user_id
            },
            "transport": {"method": "websocket", "session_id": session_id}
        }))
        .await
    }

    pub async fn get_subs(&self) -> Result<Vec<Subscription>> {
        let mut results = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut req = self
                .http
                .get(format!("{}/eventsub/subscriptions", self.api_base));
            if let Some(ref c) = cursor {
                req = req.query(&[("after", c.as_str())]);
            }
            for (k, v) in self.headers().await? {
                req = req.header(k, v);
            }
            let data: Value = req.send().await?.json().await?;
            if let Some(arr) = data.get("data").and_then(Value::as_array) {
                for item in arr {
                    let id = item
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let session_id = item
                        .get("transport")
                        .and_then(|t| t.get("session_id"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    results.push(Subscription { id, session_id });
                }
            }
            cursor = data
                .get("pagination")
                .and_then(|p| p.get("cursor"))
                .and_then(Value::as_str)
                .map(ToString::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(results)
    }

    pub async fn delete_event_sub(&self, eventsub_id: &str) -> Result<()> {
        let mut req = self
            .http
            .delete(format!("{}/eventsub/subscriptions", self.api_base))
            .query(&[("id", eventsub_id)]);
        for (k, v) in self.headers().await? {
            req = req.header(k, v);
        }
        let resp = req.send().await?;
        if resp.status().as_u16() != 204 {
            return Err(anyhow!("delete eventsub failed: {}", resp.status()));
        }
        Ok(())
    }

    pub async fn send_message(
        &self,
        broadcaster_user_id: &str,
        bot_user_id: &str,
        message: &str,
    ) -> Result<(), TwitchAccessError> {
        let body = json!({
            "broadcaster_id": broadcaster_user_id,
            "sender_id": bot_user_id,
            "message": message
        });
        let mut backoff = 1.0_f64;
        for attempt in 0..4 {
            let headers = self
                .headers()
                .await
                .map_err(|_| TwitchAccessError)?;
            let mut req = self
                .http
                .post(format!("{}/chat/messages", self.api_base))
                .json(&body);
            for (k, v) in headers {
                req = req.header(k, v);
            }
            let resp = req.send().await.map_err(|_| TwitchAccessError)?;
            let status = resp.status().as_u16();
            if status == 200 {
                return Ok(());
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
                return Err(TwitchAccessError);
            }
        }
        Err(TwitchAccessError)
    }
}
