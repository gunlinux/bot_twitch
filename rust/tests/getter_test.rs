use bot_twitch::twitch::ws::{build_ws_url, handle_metadata, DedupCache, WsAction};
use serde_json::json;

#[test]
fn handles_session_welcome() {
    let ev = json!({
        "metadata": {"message_type": "session_welcome"},
        "payload": {"session": {"id": "sess-1"}}
    });
    assert_eq!(handle_metadata(&ev), WsAction::Welcome("sess-1".into()));
}

#[test]
fn handles_keepalive_and_reconnect_and_revocation() {
    assert_eq!(
        handle_metadata(&json!({"metadata": {"message_type": "session_keepalive"}})),
        WsAction::KeepAlive
    );
    assert_eq!(
        handle_metadata(&json!({
            "metadata": {"message_type": "session_reconnect"},
            "payload": {"session": {"reconnect_url": "wss://x/ws"}}
        })),
        WsAction::Reconnect("wss://x/ws".into())
    );
    assert_eq!(
        handle_metadata(&json!({"metadata": {"message_type": "revocation"}})),
        WsAction::Revocation
    );
    assert_eq!(
        handle_metadata(&json!({"metadata": {"message_type": "notification"}})),
        WsAction::Notification
    );
}

#[test]
fn dedup_cache_drops_duplicates_and_evicts_oldest() {
    let mut cache = DedupCache::new(500);
    assert!(cache.insert("a"));
    assert!(!cache.insert("a"));
    for i in 0..500 {
        assert!(cache.insert(&format!("id{i}")));
    }
    // "a" was evicted after 500 newer ids
    assert!(cache.insert("a"));
}

#[test]
fn ws_url_adds_keepalive_only_on_initial_connect() {
    let base = "wss://eventsub.wss.twitch.tv/ws";
    assert_eq!(
        build_ws_url(base, 30, false),
        "wss://eventsub.wss.twitch.tv/ws?keepalive_timeout_seconds=30"
    );
    assert_eq!(build_ws_url("wss://x/ws?q=1", 30, true), "wss://x/ws?q=1");
}
