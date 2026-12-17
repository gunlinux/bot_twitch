use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::config::Config;
use crate::db;
use crate::events::FQueueMessage;
use crate::nats::NatsBus;
use crate::token::{TokenManager, TokenRefresher};
use crate::token_store::TokenStore;
use crate::twitch::api::{TwitchAccessError, TwitchApi};
use crate::twitch::auth::TwitchAuth;

pub const MESSAGE_TIMEOUT: Duration = Duration::from_millis(300);
const API_BASE: &str = "https://api.twitch.tv/helix";
const OUT_STREAM: &str = "TWITCH_OUT";
const OUT_CONSUMER: &str = "twitch-sender";
const OUT_SUBJECT: &str = "twitch.out";

pub struct RateLimiter {
    interval: Duration,
    last_sent: Mutex<HashMap<String, Arc<Mutex<Option<Instant>>>>>,
}

impl RateLimiter {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_sent: Mutex::new(HashMap::new()),
        }
    }

    pub async fn wait(&self, channel_id: &str) {
        let cell = {
            let mut map = self.last_sent.lock().await;
            map.entry(channel_id.to_string())
                .or_insert_with(|| Arc::new(Mutex::new(None)))
                .clone()
        };
        let mut guard = cell.lock().await;
        if let Some(last) = *guard {
            let elapsed = Instant::now().duration_since(last);
            if elapsed < self.interval {
                tokio::time::sleep(self.interval - elapsed).await;
            }
        }
        *guard = Some(Instant::now());
    }
}

pub trait MessageSender: Send + Sync {
    fn send_message(
        &self,
        message: &str,
    ) -> impl Future<Output = std::result::Result<(), TwitchAccessError>> + Send;
    fn refresh_token(&self) -> impl Future<Output = Result<()>> + Send;
}

pub struct Sender<S: MessageSender> {
    sender: S,
    rate_limiter: RateLimiter,
    channel_id: String,
}

impl<S: MessageSender> Sender<S> {
    pub fn new(sender: S, rate_limiter: RateLimiter, channel_id: String) -> Self {
        Self {
            sender,
            rate_limiter,
            channel_id,
        }
    }

    pub async fn process(&self, message: FQueueMessage) -> Result<()> {
        let data = message.data;
        let Some(text) = data.message else {
            return Ok(());
        };
        if text.is_empty() {
            return Ok(());
        }
        self.rate_limiter.wait(&self.channel_id).await;
        match self.sender.send_message(&text).await {
            Ok(()) => Ok(()),
            Err(TwitchAccessError) => {
                tracing::warn!("twitch access error, refreshing token and retrying once");
                self.sender.refresh_token().await?;
                self.sender
                    .send_message(&text)
                    .await
                    .map_err(|_| anyhow::anyhow!("twitch access error after retry"))
            }
        }
    }
}

pub struct TwitchChatSender<R: TokenRefresher + 'static> {
    api: TwitchApi<R>,
    token_manager: Arc<TokenManager<R>>,
    broadcaster_id: String,
    bot_id: String,
}

impl<R: TokenRefresher + 'static> TwitchChatSender<R> {
    pub fn new(
        api: TwitchApi<R>,
        token_manager: Arc<TokenManager<R>>,
        broadcaster_id: String,
        bot_id: String,
    ) -> Self {
        Self {
            api,
            token_manager,
            broadcaster_id,
            bot_id,
        }
    }
}

impl<R: TokenRefresher + 'static> MessageSender for TwitchChatSender<R> {
    fn send_message(
        &self,
        message: &str,
    ) -> impl Future<Output = std::result::Result<(), TwitchAccessError>> + Send {
        let broadcaster = self.broadcaster_id.clone();
        let bot = self.bot_id.clone();
        let msg = message.to_string();
        let api = &self.api;
        async move { api.send_message(&broadcaster, &bot, &msg).await }
    }

    fn refresh_token(&self) -> impl Future<Output = Result<()>> + Send {
        let manager = self.token_manager.clone();
        async move { manager.refresh_token().await }
    }
}

pub async fn run(config: Config) -> Result<()> {
    let conn = std::sync::Arc::new(std::sync::Mutex::new(db::open(&config.db_path)?));
    let token_file = std::env::var("TOKEN_FILE").unwrap_or_else(|_| "tokens.json".into());
    let store = TokenStore::new(conn, "bot");
    store.import_json_if_absent(std::path::Path::new(&token_file))?;
    let auth = TwitchAuth::new(&config.client_id, &config.client_secret);
    let mut manager = TokenManager::new(store, auth);
    manager.load_real_token()?;
    if let Err(e) = manager.refresh_token().await {
        tracing::warn!("initial token refresh error: {e}");
    }
    let manager = Arc::new(manager);
    let api = TwitchApi::new(manager.clone(), API_BASE)?;
    let chat_sender = TwitchChatSender::new(
        api,
        manager,
        config.owner_id.clone(),
        config.bot_id.clone(),
    );
    let sender = Arc::new(Sender::new(
        chat_sender,
        RateLimiter::new(MESSAGE_TIMEOUT),
        config.owner_id.clone(),
    ));
    let bus = NatsBus::connect(&config.nats_url).await?;
    if let Err(e) = sender
        .sender
        .send_message("> sendbot rejoin chat")
        .await
    {
        tracing::warn!("rejoin announce failed: {e}");
    }
    let handler_sender = sender.clone();
    bus.consume(
        OUT_STREAM,
        OUT_CONSUMER,
        OUT_SUBJECT,
        move |msg| {
            let sender = handler_sender.clone();
            async move { sender.process(msg).await }
        },
    )
    .await
}
