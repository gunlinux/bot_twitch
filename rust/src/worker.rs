use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use tokio::sync::Mutex;
use tokio_postgres::Client;

use crate::commands::{import_markdown, CommandKind, CommandRegistry};
use crate::config::Config;
use crate::db;
use crate::events::{from_queue_text, FQueueEvent, FQueueMessage};
use crate::nats::NatsBus;

const ADMIN: &str = "gunlinux";
const EVENTS_STREAM: &str = "TWITCH_EVENTS";
const EVENTS_CONSUMER: &str = "twitch-worker";
const EVENTS_SUBJECT: &str = "twitch.events";
const OUT_SUBJECT: &str = "twitch.out";

fn mssg_event(message: String) -> FQueueEvent {
    FQueueEvent {
        event_type: "mssg".into(),
        billing_system: None,
        user_name: None,
        amount: None,
        currency: None,
        message: Some(message),
        event: None,
    }
}

pub async fn handle_message(
    registry: &mut CommandRegistry,
    conn: &Client,
    command_dir: &Path,
    msg: &FQueueMessage,
    admin: &str,
) -> Option<FQueueEvent> {
    if msg.data.event_type == "CHANNEL_MESSAGE" {
        let text = msg.data.message.clone().unwrap_or_default();
        if text.is_empty() {
            return None;
        }
        let entry = registry.get_command(&text)?;
        let name = entry.name.clone();
        let is_reload = matches!(entry.kind, CommandKind::AdminReload);
        if name.starts_with('$') {
            let user = msg.data.user_name.clone().unwrap_or_default();
            if user.to_lowercase() != admin.to_lowercase() {
                tracing::debug!("non-admin {user} attempted admin command {name}");
                return None;
            }
            if is_reload {
                if let Err(e) = import_markdown(conn, command_dir).await {
                    tracing::warn!("command import failed: {e}");
                }
                if let Err(e) = registry.reload(conn).await {
                    tracing::warn!("command reload failed: {e}");
                }
            }
            return None;
        }
        let event = from_queue_text(msg.data.user_name.as_deref().unwrap_or(""), &text);
        return registry.run(&text, &event).await.map(mssg_event);
    }
    const KNOWN_NOTIFICATIONS: [&str; 6] = [
        "CHANNEL_FOLLOW",
        "CHANNEL_RAID",
        "CHANNEL_SUBSCRIBE",
        "CHANNEL_RESUBSCRIBE",
        "CUSTOM_REWARD",
        "CHANNEL_CHAT_NOTIFICATION",
    ];
    if !KNOWN_NOTIFICATIONS.contains(&msg.data.event_type.as_str()) {
        return None;
    }
    if let Some(message) = &msg.data.message {
        if !message.is_empty() {
            return Some(mssg_event(message.clone()));
        }
    }
    None
}

pub async fn run(config: Config) -> Result<()> {
    let conn = db::open(&config.database_url).await?;
    import_markdown(&conn, &config.command_dir).await?;
    let registry = CommandRegistry::load(&conn).await?;
    let bus = NatsBus::connect(&config.nats_url).await?;
    let state = Arc::new(Mutex::new((conn, registry)));
    let command_dir = config.command_dir.clone();

    let handler_bus = bus.clone();
    let handler_state = state.clone();
    let handler_dir = command_dir.clone();
    bus.consume(EVENTS_STREAM, EVENTS_CONSUMER, EVENTS_SUBJECT, move |msg| {
        let state = handler_state.clone();
        let dir = handler_dir.clone();
        let bus = handler_bus.clone();
        async move {
            let out = {
                let mut guard = state.lock().await;
                let (conn, registry) = &mut *guard;
                handle_message(registry, &*conn, &dir, &msg, ADMIN).await
            };
            if let Some(data) = out {
                let outgoing = FQueueMessage {
                    event: "mssg".into(),
                    source: String::new(),
                    data,
                };
                bus.publish_json(OUT_SUBJECT, &outgoing).await?;
            }
            Ok(())
        }
    })
    .await
}

#[allow(dead_code)]
fn _paths(_: &Path) {}
