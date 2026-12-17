use bot_twitch::events::{
    create_event_from_subevent, retwitch_to_queue, EventType, FQueueEvent, FQueueMessage,
};
use serde_json::json;

fn sub(sub_type: &str, event: serde_json::Value) -> serde_json::Value {
    json!({
        "metadata": {"subscription_type": sub_type},
        "payload": {"event": event}
    })
}

#[test]
fn raid_message() {
    let ev = create_event_from_subevent(&sub(
        "channel.raid",
        json!({
            "from_broadcaster_user_id": "u1",
            "from_broadcaster_user_login": "login",
            "from_broadcaster_user_name": "Alice",
            "viewers": 42
        }),
    ))
    .unwrap();
    assert_eq!(ev.event_type, EventType::ChannelRaid);
    assert_eq!(ev.user_name, "Alice");
    assert_eq!(
        ev.message().as_deref(),
        Some("Alice just raid channel with 42")
    );
}

#[test]
fn custom_reward_message() {
    let ev = create_event_from_subevent(&sub(
        "channel.channel_points_custom_reward_redemption.add",
        json!({
            "user_id": "u1",
            "user_login": "login",
            "user_name": "Bob",
            "reward": {"title": "Hydrate", "cost": 100}
        }),
    ))
    .unwrap();
    assert_eq!(ev.message().as_deref(), Some("Bob took reward Hydrate"));
}

#[test]
fn follow_message() {
    let ev = create_event_from_subevent(&sub(
        "channel.follow",
        json!({"user_id": "u1", "user_login": "l", "user_name": "Carol"}),
    ))
    .unwrap();
    assert_eq!(ev.message().as_deref(), Some("Carol followed channel"));
}

#[test]
fn chat_message_text() {
    let ev = create_event_from_subevent(&sub(
        "channel.chat.message",
        json!({
            "chatter_user_id": "u1",
            "chatter_user_login": "l",
            "chatter_user_name": "Dave",
            "message": {"text": "!beer"}
        }),
    ))
    .unwrap();
    assert_eq!(ev.message().as_deref(), Some("!beer"));
    assert_eq!(ev.user_name, "Dave");
}

#[test]
fn subscribe_message() {
    let ev = create_event_from_subevent(&sub(
        "channel.subscribe",
        json!({"user_id": "u1", "user_login": "l", "user_name": "Eve", "tier": "1000"}),
    ))
    .unwrap();
    assert_eq!(
        ev.message().as_deref(),
        Some("Eve just subscribed to channel (1000)")
    );
}

#[test]
fn resubscribe_message() {
    let ev = create_event_from_subevent(&sub(
        "channel.subscription.message",
        json!({
            "user_id": "u1",
            "user_login": "l",
            "user_name": "Frank",
            "tier": "2000",
            "message": {"text": "love it"}
        }),
    ))
    .unwrap();
    assert_eq!(
        ev.message().as_deref(),
        Some("Frank just resubscribed to channel (2000) with message love it")
    );
}

#[test]
fn watch_streak_uses_system_message_when_present() {
    let ev = create_event_from_subevent(&sub(
        "channel.chat.notification",
        json!({
            "notice_type": "watch_streak",
            "chatter_user_name": "Gina",
            "system_message": "Gina watched 5 streams in a row!",
            "watch_streak": {"watch_streak_months": 5}
        }),
    ))
    .unwrap();
    assert_eq!(
        ev.message().as_deref(),
        Some("Gina watched 5 streams in a row!")
    );
}

#[test]
fn watch_streak_without_system_message() {
    let ev = create_event_from_subevent(&sub(
        "channel.chat.notification",
        json!({
            "notice_type": "watch_streak",
            "chatter_user_name": "Gina",
            "system_message": "",
            "watch_streak": {"watch_streak_months": 5}
        }),
    ))
    .unwrap();
    assert_eq!(
        ev.message().as_deref(),
        Some("Gina just hit a watch streak of 5")
    );
}

#[test]
fn non_watch_streak_notification_is_ignored() {
    let ev = create_event_from_subevent(&sub(
        "channel.chat.notification",
        json!({"notice_type": "sub", "chatter_user_name": "Gina"}),
    ));
    assert!(ev.is_none());
}

#[test]
fn unknown_subscription_is_ignored() {
    assert!(create_event_from_subevent(&sub("channel.unknown", json!({}))).is_none());
}

#[test]
fn queue_message_serialization_matches_python_shape() {
    let ev = create_event_from_subevent(&sub(
        "channel.follow",
        json!({"user_id": "u1", "user_login": "l", "user_name": "Carol"}),
    ))
    .unwrap();
    let msg = retwitch_to_queue(&ev, "retwitch_getter");
    let v = serde_json::to_value(&msg).unwrap();
    assert_eq!(v["event"], "CHANNEL_FOLLOW");
    assert_eq!(v["source"], "retwitch_getter");
    assert_eq!(v["data"]["event_type"], "CHANNEL_FOLLOW");
    assert_eq!(v["data"]["user_name"], "Carol");
    assert_eq!(v["data"]["message"], "Carol followed channel");
    assert!(v["data"].get("billing_system").is_some());
    assert!(v["data"]["billing_system"].is_null());
    assert!(v["data"]["amount"].is_null());
}

#[test]
fn queue_structs_roundtrip() {
    let msg = FQueueMessage {
        event: "CHANNEL_MESSAGE".into(),
        source: "retwitch_getter".into(),
        data: FQueueEvent {
            event_type: "CHANNEL_MESSAGE".into(),
            billing_system: None,
            user_name: Some("u".into()),
            amount: None,
            currency: None,
            message: Some("!beer".into()),
            event: None,
        },
    };
    let json = serde_json::to_string(&msg).unwrap();
    let back: FQueueMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(back.data.message.as_deref(), Some("!beer"));
}

#[test]
fn follow_event_payload_is_empty_object() {
    let ev = create_event_from_subevent(&sub(
        "channel.follow",
        json!({"user_id": "u1", "user_login": "l", "user_name": "Carol", "followed_at": "x"}),
    ))
    .unwrap();
    let q = retwitch_to_queue(&ev, "retwitch_getter");
    assert_eq!(q.data.event.unwrap(), json!({}));
}

#[test]
fn chat_message_projects_python_event_fields() {
    let ev = create_event_from_subevent(&sub(
        "channel.chat.message",
        json!({
            "chatter_user_id": "u1",
            "chatter_user_login": "l",
            "chatter_user_name": "Dave",
            "message": {"text": "!beer"},
            "message_type": "text",
            "reply": null,
            "channel_points_custom_reward_id": "rw1"
        }),
    ))
    .unwrap();
    let q = retwitch_to_queue(&ev, "retwitch_getter");
    assert_eq!(
        q.data.event.unwrap(),
        json!({
            "text": "!beer",
            "message_type": "text",
            "reply": null,
            "channel_points_custom_reward_id": "rw1"
        })
    );
}

#[test]
fn custom_reward_projects_flat_fields() {
    let ev = create_event_from_subevent(&sub(
        "channel.channel_points_custom_reward_redemption.add",
        json!({
            "user_id": "u1",
            "user_login": "l",
            "user_name": "Bob",
            "status": "unfulfilled",
            "user_input": "hi",
            "reward": {"title": "Hydrate", "cost": 100}
        }),
    ))
    .unwrap();
    let q = retwitch_to_queue(&ev, "retwitch_getter");
    assert_eq!(
        q.data.event.unwrap(),
        json!({
            "status": "unfulfilled",
            "user_input": "hi",
            "title": "Hydrate",
            "cost": 100
        })
    );
}

#[test]
fn watch_streak_projects_python_event_fields() {
    let ev = create_event_from_subevent(&sub(
        "channel.chat.notification",
        json!({
            "notice_type": "watch_streak",
            "chatter_user_name": "Gina",
            "system_message": "msg",
            "watch_streak": {"watch_streak_months": 5}
        }),
    ))
    .unwrap();
    let q = retwitch_to_queue(&ev, "retwitch_getter");
    assert_eq!(
        q.data.event.unwrap(),
        json!({
            "notice_type": "watch_streak",
            "system_message": "msg",
            "streak": 5
        })
    );
}
