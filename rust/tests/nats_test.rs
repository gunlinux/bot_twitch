use bot_twitch::events::{FQueueEvent, FQueueMessage};

#[test]
fn queue_message_bytes_match_python_shape() {
    let msg = FQueueMessage {
        event: "CHANNEL_MESSAGE".into(),
        source: "retwitch_getter".into(),
        data: FQueueEvent {
            event_type: "CHANNEL_MESSAGE".into(),
            billing_system: None,
            user_name: Some("Dave".into()),
            amount: None,
            currency: None,
            message: Some("!beer".into()),
            event: Some(serde_json::json!({"text": "!beer"})),
        },
    };
    let s = serde_json::to_string(&msg).unwrap();
    assert_eq!(
        s,
        r#"{"event":"CHANNEL_MESSAGE","data":{"event_type":"CHANNEL_MESSAGE","billing_system":null,"user_name":"Dave","amount":null,"currency":null,"message":"!beer","event":{"text":"!beer"}},"source":"retwitch_getter"}"#
    );
}
