use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    ChannelFollow,
    ChannelRaid,
    ChannelMessage,
    ChannelSubscribe,
    ChannelResubscribe,
    CustomReward,
    ChannelChatNotification,
}

impl EventType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ChannelFollow => "channel.follow",
            Self::ChannelRaid => "channel.raid",
            Self::ChannelMessage => "channel.chat.message",
            Self::ChannelSubscribe => "channel.subscribe",
            Self::ChannelResubscribe => "channel.subscription.message",
            Self::CustomReward => "channel.channel_points_custom_reward_redemption.add",
            Self::ChannelChatNotification => "channel.chat.notification",
        }
    }

    pub fn from_sub_type(s: &str) -> Option<Self> {
        match s {
            "channel.follow" => Some(Self::ChannelFollow),
            "channel.raid" => Some(Self::ChannelRaid),
            "channel.chat.message" => Some(Self::ChannelMessage),
            "channel.subscribe" => Some(Self::ChannelSubscribe),
            "channel.subscription.message" => Some(Self::ChannelResubscribe),
            "channel.channel_points_custom_reward_redemption.add" => Some(Self::CustomReward),
            "channel.chat.notification" => Some(Self::ChannelChatNotification),
            _ => None,
        }
    }

    pub fn name(self) -> String {
        match self {
            Self::ChannelFollow => "CHANNEL_FOLLOW",
            Self::ChannelRaid => "CHANNEL_RAID",
            Self::ChannelMessage => "CHANNEL_MESSAGE",
            Self::ChannelSubscribe => "CHANNEL_SUBSCRIBE",
            Self::ChannelResubscribe => "CHANNEL_RESUBSCRIBE",
            Self::CustomReward => "CUSTOM_REWARD",
            Self::ChannelChatNotification => "CHANNEL_CHAT_NOTIFICATION",
        }
        .to_string()
    }
}

#[derive(Debug, Clone)]
enum KindData {
    Raid {
        viewers: String,
    },
    CustomReward {
        title: String,
    },
    Follow,
    ChatMessage {
        text: String,
    },
    Subscribe {
        tier: String,
    },
    Resubscribe {
        tier: String,
        text: String,
    },
    WatchStreak {
        system_message: String,
        streak: String,
        text: String,
    },
}

#[derive(Debug, Clone)]
pub struct RetwitchEvent {
    pub event_type: EventType,
    pub user_id: String,
    pub user_login: String,
    pub user_name: String,
    pub event: Value,
    kind: KindData,
}

fn str_of(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn val_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "None".to_string(),
        Some(Value::Bool(b)) => if *b { "True" } else { "False" }.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(other) => other.to_string(),
    }
}

impl RetwitchEvent {
    pub fn message(&self) -> Option<String> {
        Some(match &self.kind {
            KindData::Raid { viewers } => {
                format!("{} just raid channel with {}", self.user_name, viewers)
            }
            KindData::CustomReward { title } => {
                format!("{} took reward {}", self.user_name, title)
            }
            KindData::Follow => format!("{} followed channel", self.user_name),
            KindData::ChatMessage { text } => text.clone(),
            KindData::Subscribe { tier } => {
                format!("{} just subscribed to channel ({})", self.user_name, tier)
            }
            KindData::Resubscribe { tier, text } => format!(
                "{} just resubscribed to channel ({}) with message {}",
                self.user_name, tier, text
            ),
            KindData::WatchStreak {
                system_message,
                streak,
                text,
            } => {
                if !system_message.is_empty() {
                    system_message.clone()
                } else if !text.is_empty() {
                    format!(
                        "{} just hit a watch streak of {}: {}",
                        self.user_name, streak, text
                    )
                } else {
                    format!("{} just hit a watch streak of {}", self.user_name, streak)
                }
            }
        })
    }
}

pub fn create_event_from_subevent(data: &Value) -> Option<RetwitchEvent> {
    let sub_type = data.get("metadata")?.get("subscription_type")?.as_str()?;
    let event_type = EventType::from_sub_type(sub_type)?;
    let event = data.get("payload")?.get("event")?.clone();

    let (user_id, user_login, user_name, kind) = match event_type {
        EventType::ChannelRaid => (
            str_of(&event, "from_broadcaster_user_id"),
            str_of(&event, "from_broadcaster_user_login"),
            str_of(&event, "from_broadcaster_user_name"),
            KindData::Raid {
                viewers: val_str(event.get("viewers")),
            },
        ),
        EventType::CustomReward => (
            str_of(&event, "user_id"),
            str_of(&event, "user_login"),
            str_of(&event, "user_name"),
            KindData::CustomReward {
                title: val_str(event.get("reward").and_then(|r| r.get("title"))),
            },
        ),
        EventType::ChannelFollow => (
            str_of(&event, "user_id"),
            str_of(&event, "user_login"),
            str_of(&event, "user_name"),
            KindData::Follow,
        ),
        EventType::ChannelMessage => (
            str_of(&event, "chatter_user_id"),
            str_of(&event, "chatter_user_login"),
            str_of(&event, "chatter_user_name"),
            KindData::ChatMessage {
                text: str_of(event.get("message").unwrap_or(&Value::Null), "text"),
            },
        ),
        EventType::ChannelSubscribe => (
            str_of(&event, "user_id"),
            str_of(&event, "user_login"),
            str_of(&event, "user_name"),
            KindData::Subscribe {
                tier: val_str(event.get("tier")),
            },
        ),
        EventType::ChannelResubscribe => (
            str_of(&event, "user_id"),
            str_of(&event, "user_login"),
            str_of(&event, "user_name"),
            KindData::Resubscribe {
                tier: val_str(event.get("tier")),
                text: str_of(event.get("message").unwrap_or(&Value::Null), "text"),
            },
        ),
        EventType::ChannelChatNotification => {
            if event.get("notice_type").and_then(Value::as_str) != Some("watch_streak") {
                return None;
            }
            let streak = event
                .get("watch_streak")
                .and_then(|w| w.get("watch_streak_months"));
            (
                str_of(&event, "chatter_user_id"),
                str_of(&event, "chatter_user_login"),
                str_of(&event, "chatter_user_name"),
                KindData::WatchStreak {
                    system_message: str_of(&event, "system_message"),
                    streak: val_str(streak),
                    text: str_of(&event, "text"),
                },
            )
        }
    };

    let projected = match event_type {
        EventType::ChannelRaid => serde_json::json!({
            "viewers": event.get("viewers").cloned().unwrap_or(Value::Null)
        }),
        EventType::CustomReward => serde_json::json!({
            "status": str_of(&event, "status"),
            "user_input": str_of(&event, "user_input"),
            "title": event.get("reward").and_then(|r| r.get("title")).cloned().unwrap_or(Value::Null),
            "cost": event.get("reward").and_then(|r| r.get("cost")).cloned().unwrap_or(Value::Null),
        }),
        EventType::ChannelFollow => serde_json::json!({}),
        EventType::ChannelMessage => serde_json::json!({
            "text": event.get("message").and_then(|m| m.get("text")).and_then(Value::as_str).unwrap_or_default(),
            "message_type": str_of(&event, "message_type"),
            "reply": event.get("reply").cloned().unwrap_or(Value::Null),
            "channel_points_custom_reward_id": event.get("channel_points_custom_reward_id").cloned().unwrap_or(Value::Null),
        }),
        EventType::ChannelSubscribe => serde_json::json!({
            "tier": event.get("tier").cloned().unwrap_or(Value::Null),
            "is_gift": event.get("is_gift").cloned().unwrap_or(serde_json::json!(false)),
        }),
        EventType::ChannelResubscribe => serde_json::json!({
            "text": event.get("message").and_then(|m| m.get("text")).and_then(Value::as_str).unwrap_or_default(),
            "tier": event.get("tier").cloned().unwrap_or(Value::Null),
            "cumulative_months": event.get("cumulative_months").cloned().unwrap_or(serde_json::json!(0)),
            "streak_months": event.get("streak_months").cloned().unwrap_or(Value::Null),
            "duration_months": event.get("duration_months").cloned().unwrap_or(serde_json::json!(0)),
        }),
        EventType::ChannelChatNotification => serde_json::json!({
            "notice_type": str_of(&event, "notice_type"),
            "system_message": str_of(&event, "system_message"),
            "streak": event.get("watch_streak").and_then(|w| w.get("watch_streak_months")).cloned().unwrap_or(Value::Null),
        }),
    };

    Some(RetwitchEvent {
        event_type,
        user_id,
        user_login,
        user_name,
        event: projected,
        kind,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FQueueEvent {
    pub event_type: String,
    pub billing_system: Option<String>,
    pub user_name: Option<String>,
    pub amount: Option<f64>,
    pub currency: Option<String>,
    pub message: Option<String>,
    pub event: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FQueueMessage {
    pub event: String,
    pub data: FQueueEvent,
    pub source: String,
}

pub fn retwitch_to_queue(retwitch_event: &RetwitchEvent, source: &str) -> FQueueMessage {
    let event_type = retwitch_event.event_type.name();
    FQueueMessage {
        event: event_type.clone(),
        source: source.to_string(),
        data: FQueueEvent {
            event_type,
            billing_system: None,
            user_name: Some(retwitch_event.user_name.clone()),
            amount: None,
            currency: None,
            message: retwitch_event.message(),
            event: Some(retwitch_event.event.clone()),
        },
    }
}

pub fn from_queue_text(user_name: &str, text: &str) -> RetwitchEvent {
    RetwitchEvent {
        event_type: EventType::ChannelMessage,
        user_id: String::new(),
        user_login: String::new(),
        user_name: user_name.to_string(),
        event: serde_json::json!({"text": text}),
        kind: KindData::ChatMessage {
            text: text.to_string(),
        },
    }
}
