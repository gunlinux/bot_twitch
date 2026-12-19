use std::sync::Arc;

use bot_twitch::db;
use bot_twitch::token::{TokenError, TokenManager, TokenRefresher, TokenResponse};
use bot_twitch::token_store::TokenStore;
use bot_twitch::twitch::api::{TwitchAccessError, TwitchApi};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

#[derive(Clone)]
struct NoRefresh;

impl TokenRefresher for NoRefresh {
    fn client_id(&self) -> &str {
        "cid"
    }
    async fn refresh_token(&self, _t: &TokenResponse) -> Result<TokenResponse, TokenError> {
        Err(TokenError::Status(500))
    }
}

async fn manager() -> Arc<TokenManager<NoRefresh>> {
    let db = common::scratch_db()
        .await
        .expect("TEST_DATABASE_URL is required for this test");
    let conn = db::open(&db.url).await.unwrap();
    // Keep the scratch database alive for the duration of the test.
    std::mem::forget(db);
    let store = TokenStore::new(conn, "bot");
    store
        .save(&TokenResponse {
            access_token: "tok".into(),
            expires_in: 100_000,
            token_type: "bearer".into(),
            refresh_token: "r".into(),
            last_updated: 4_000_000_000.0,
        })
        .await
        .unwrap();
    let mut m = TokenManager::new(store, NoRefresh);
    m.load_real_token().await.unwrap();
    Arc::new(m)
}

#[tokio::test]
async fn follow_subscription_is_v2_with_moderator_condition() {
    if std::env::var("TEST_DATABASE_URL").is_err() {
        return;
    }
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/eventsub/subscriptions"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .and(body_json(serde_json::json!({
            "type": "channel.follow",
            "version": "2",
            "condition": {
                "broadcaster_user_id": "b1",
                "moderator_user_id": "m1"
            },
            "transport": {"method": "websocket", "session_id": "s1"}
        })))
        .respond_with(ResponseTemplate::new(202).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;
    let api = TwitchApi::new(manager().await, server.uri()).unwrap();
    api.create_sub_channel_follow("s1", "b1", "m1")
        .await
        .unwrap();
}

#[tokio::test]
async fn get_subs_follows_cursor_pages() {
    if std::env::var("TEST_DATABASE_URL").is_err() {
        return;
    }
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/eventsub/subscriptions"))
        .and(query_param("after", "c2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{"id": "2", "transport": {"session_id": "s1"}}],
            "pagination": {}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/eventsub/subscriptions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{"id": "1", "transport": {"session_id": "old"}}],
            "pagination": {"cursor": "c2"}
        })))
        .mount(&server)
        .await;
    let api = TwitchApi::new(manager().await, server.uri()).unwrap();
    let subs = api.get_subs().await.unwrap();
    assert_eq!(subs.len(), 2);
    assert_eq!(subs[0].id, "1");
    assert_eq!(subs[1].id, "2");
}

#[tokio::test]
async fn send_message_retries_429_then_succeeds() {
    if std::env::var("TEST_DATABASE_URL").is_err() {
        return;
    }
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/messages"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "0"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/chat/messages"))
        .and(body_json(serde_json::json!({
            "broadcaster_id": "b1",
            "sender_id": "u1",
            "message": "hi"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(&server)
        .await;
    let api = TwitchApi::new(manager().await, server.uri()).unwrap();
    api.send_message("b1", "u1", "hi").await.unwrap();
}

#[tokio::test]
async fn send_message_returns_access_error_on_400() {
    if std::env::var("TEST_DATABASE_URL").is_err() {
        return;
    }
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/messages"))
        .respond_with(ResponseTemplate::new(400))
        .mount(&server)
        .await;
    let api = TwitchApi::new(manager().await, server.uri()).unwrap();
    let err = api.send_message("b1", "u1", "hi").await.unwrap_err();
    let _: TwitchAccessError = err;
}
