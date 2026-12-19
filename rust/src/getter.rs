use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use crate::config::Config;
use crate::db;
use crate::events::{create_event_from_subevent, retwitch_to_queue};
use crate::nats::NatsBus;
use crate::token::{TokenManager, TokenResponse};
use crate::token_store::TokenStore;
use crate::twitch::api::TwitchApi;
use crate::twitch::auth::TwitchAuth;
use crate::twitch::ws::{build_ws_url, handle_metadata, DedupCache, WsAction};

const WS_URL: &str = "wss://eventsub.wss.twitch.tv/ws";
const API_BASE: &str = "https://api.twitch.tv/helix";
const KEEP_ALIVE_TIMEOUT: u64 = 30;
const DEDUP_MAX_SIZE: usize = 500;
const EVENTS_SUBJECT: &str = "twitch.events";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClientKind {
    Bot,
    Channel,
}

async fn make_token_manager(
    conn: crate::db::DbClient,
    name: &'static str,
    token_file: &str,
    auth: TwitchAuth,
) -> Result<Arc<TokenManager<TwitchAuth>>> {
    let store = TokenStore::new(conn, name);
    let path = std::path::Path::new(token_file);
    store.import_json_if_absent(path).await?;
    let mut manager = TokenManager::new(store, auth);
    manager.load_real_token().await?;
    Ok(Arc::new(manager))
}

async fn create_subs(
    api: &TwitchApi<TwitchAuth>,
    session_id: &str,
    owner_id: &str,
    bot_id: &str,
    kind: ClientKind,
) -> Result<()> {
    match kind {
        ClientKind::Bot => {
            api.create_sub_chat_message(session_id, owner_id, bot_id)
                .await?;
            api.create_sub_channel_follow(session_id, owner_id, bot_id)
                .await?;
            api.create_sub_channel_chat_notification(session_id, owner_id, bot_id)
                .await?;
        }
        ClientKind::Channel => {
            api.create_sub_channel_subscribe(session_id, owner_id)
                .await?;
            api.create_sub_channel_raid(session_id, owner_id).await?;
            api.create_sub_custom_reward_redemption_add(session_id, owner_id)
                .await?;
        }
    }
    Ok(())
}

async fn run_client(
    kind: ClientKind,
    token_manager: Arc<TokenManager<TwitchAuth>>,
    owner_id: String,
    bot_id: String,
    bus: NatsBus,
) -> Result<()> {
    let api = TwitchApi::new(token_manager, API_BASE)?;
    let mut dedup = DedupCache::new(DEDUP_MAX_SIZE);
    let mut backoff = 1.0_f64;
    let mut connect_url = String::new();
    let mut is_reconnect = false;
    loop {
        let url = if is_reconnect {
            connect_url.clone()
        } else {
            build_ws_url(WS_URL, KEEP_ALIVE_TIMEOUT, false)
        };
        tracing::info!("connecting to {url}");
        let (mut ws, _) = match tokio_tungstenite::connect_async(url.as_str()).await {
            Ok(conn) => conn,
            Err(e) => {
                tracing::warn!("ws connect error: {e}");
                let delay = backoff + rand::random::<f64>() * backoff * 0.1;
                tokio::time::sleep(Duration::from_secs_f64(delay.min(60.0))).await;
                backoff = (backoff * 2.0).min(60.0);
                is_reconnect = false;
                continue;
            }
        };

        let mut session_id: Option<String> = None;
        let mut need_subs = !is_reconnect;
        let mut next_reconnect: Option<String> = None;
        let mut last_seen = Instant::now();

        loop {
            let timeout = Duration::from_secs(KEEP_ALIVE_TIMEOUT * 2);
            let remaining = timeout
                .checked_sub(last_seen.elapsed())
                .unwrap_or_else(|| Duration::from_secs(0));
            let msg = match tokio::time::timeout(remaining, ws.next()).await {
                Ok(Some(Ok(m))) => m,
                Ok(Some(Err(e))) => {
                    tracing::warn!("ws read error: {e}");
                    break;
                }
                Ok(None) => {
                    tracing::info!("ws stream ended");
                    break;
                }
                Err(_) => {
                    tracing::warn!("ws keepalive timeout, reconnecting");
                    break;
                }
            };
            let text = match msg {
                Message::Text(t) => t.to_string(),
                Message::Ping(_) | Message::Pong(_) => continue,
                Message::Close(_) => break,
                _ => continue,
            };
            last_seen = Instant::now();
            let event: serde_json::Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("ws bad json: {e}");
                    continue;
                }
            };
            match handle_metadata(&event) {
                WsAction::Welcome(id) => {
                    tracing::info!("session welcome {id}");
                    session_id = Some(id.clone());
                    if need_subs {
                        if let Err(e) = create_subs(&api, &id, &owner_id, &bot_id, kind).await {
                            tracing::warn!("create subs failed, reconnecting: {e}");
                            break;
                        }
                        match api.get_subs().await {
                            Ok(subs) => {
                                for sub in subs {
                                    if sub.session_id != id {
                                        if let Err(e) = api.delete_event_sub(&sub.id).await {
                                            tracing::warn!("delete stale sub failed: {e}");
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                tracing::warn!("get subs failed, reconnecting: {e}");
                                break;
                            }
                        }
                        need_subs = false;
                    }
                    backoff = 1.0;
                }
                WsAction::KeepAlive => {}
                WsAction::Reconnect(url) => {
                    tracing::info!("session reconnect requested");
                    next_reconnect = Some(url);
                    let _ = ws.send(Message::Close(None)).await;
                    break;
                }
                WsAction::Revocation => {
                    tracing::warn!("session revoked");
                    let _ = ws.send(Message::Close(None)).await;
                    break;
                }
                WsAction::Notification => {
                    if session_id.is_none() {
                        continue;
                    }
                    let message_id = event
                        .get("metadata")
                        .and_then(|m| m.get("message_id"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    if !message_id.is_empty() && !dedup.insert(message_id) {
                        tracing::debug!("duplicate message_id {message_id}");
                        continue;
                    }
                    if let Some(new_event) = create_event_from_subevent(&event) {
                        let payload = retwitch_to_queue(&new_event, "retwitch_getter");
                        if let Err(e) = bus.publish_json(EVENTS_SUBJECT, &payload).await {
                            tracing::warn!("publish failed: {e}");
                        }
                    }
                }
                WsAction::Ignore => {}
            }
        }

        if let Some(url) = next_reconnect {
            connect_url = url;
            is_reconnect = true;
        } else {
            is_reconnect = false;
            connect_url.clear();
            let delay = backoff + rand::random::<f64>() * backoff * 0.1;
            tokio::time::sleep(Duration::from_secs_f64(delay.min(60.0))).await;
            backoff = (backoff * 2.0).min(60.0);
        }
    }
}

pub async fn run(config: Config) -> Result<()> {
    let conn = db::open(&config.database_url).await?;
    let token_file = std::env::var("TOKEN_FILE").unwrap_or_else(|_| "tokens.json".into());
    let channel_token_file =
        std::env::var("CHANNEL_TOKEN_FILE").unwrap_or_else(|_| "channels_tokens.json".into());

    let bot_auth = TwitchAuth::new(&config.client_id, &config.client_secret);
    let bot_manager = make_token_manager(conn.clone(), "bot", &token_file, bot_auth).await?;
    let bot_manager =
        Arc::try_unwrap(bot_manager).map_err(|_| anyhow::anyhow!("bot token manager shared"))?;
    refresh_on_start(&bot_manager).await?;
    let bot_manager = Arc::new(bot_manager);

    let channel_auth = TwitchAuth::new(&config.client_id, &config.client_secret);
    let channel_manager =
        make_token_manager(conn, "channel", &channel_token_file, channel_auth).await?;
    let channel_manager = Arc::try_unwrap(channel_manager)
        .map_err(|_| anyhow::anyhow!("channel token manager shared"))?;
    refresh_on_start(&channel_manager).await?;
    let channel_manager = Arc::new(channel_manager);

    let bus = NatsBus::connect(&config.nats_url).await?;
    let bot_bus = bus.clone();
    let channel_bus = bus;
    tokio::try_join!(
        run_client(
            ClientKind::Bot,
            bot_manager,
            config.owner_id.clone(),
            config.bot_id.clone(),
            bot_bus
        ),
        run_client(
            ClientKind::Channel,
            channel_manager,
            config.owner_id.clone(),
            config.bot_id.clone(),
            channel_bus
        )
    )?;
    Ok(())
}

async fn refresh_on_start(manager: &TokenManager<TwitchAuth>) -> Result<()> {
    if let Err(e) = manager.refresh_token().await {
        tracing::warn!("initial token refresh error: {e}");
    }
    Ok(())
}

// Keep TokenResponse imported for type inference in tests/docs.
#[allow(dead_code)]
fn _token_type(_t: &TokenResponse) {}
