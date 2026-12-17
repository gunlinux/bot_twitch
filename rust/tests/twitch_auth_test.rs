use bot_twitch::token::{TokenError, TokenResponse};
use bot_twitch::twitch::auth::TwitchAuth;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn refresh_token_returns_parsed_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": "a",
            "expires_in": 14400,
            "token_type": "bearer",
            "refresh_token": "r"
        })))
        .mount(&server)
        .await;
    let auth = TwitchAuth::new("cid", "secret").with_token_url(format!("{}/token", server.uri()));
    let out = auth
        .refresh_token(&TokenResponse {
            access_token: "old".into(),
            expires_in: 14400,
            token_type: "bearer".into(),
            refresh_token: "oldr".into(),
            last_updated: 1.0,
        })
        .await
        .unwrap();
    assert_eq!(out.access_token, "a");
    assert_eq!(out.refresh_token, "r");
    assert!(out.last_updated > 1_000_000.0);
}

#[tokio::test]
async fn retries_429_honoring_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "0"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": "after429",
            "expires_in": 14400,
            "token_type": "bearer"
        })))
        .mount(&server)
        .await;
    let auth = TwitchAuth::new("cid", "secret").with_token_url(format!("{}/token", server.uri()));
    let out = auth
        .refresh_token(&TokenResponse {
            access_token: "old".into(),
            expires_in: 14400,
            token_type: "bearer".into(),
            refresh_token: "oldr".into(),
            last_updated: 1.0,
        })
        .await
        .unwrap();
    assert_eq!(out.access_token, "after429");
}

#[tokio::test]
async fn returns_status_error_without_retry_on_400() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(400))
        .expect(1)
        .mount(&server)
        .await;
    let auth = TwitchAuth::new("cid", "secret").with_token_url(format!("{}/token", server.uri()));
    let err = auth
        .refresh_token(&TokenResponse {
            access_token: "old".into(),
            expires_in: 14400,
            token_type: "bearer".into(),
            refresh_token: "oldr".into(),
            last_updated: 1.0,
        })
        .await
        .unwrap_err();
    assert!(matches!(err, TokenError::Status(400)));
}

#[test]
fn code_url_contains_scopes() {
    let auth = TwitchAuth::new("cid", "secret");
    let url = auth.generate_code_url();
    assert!(url.starts_with("https://id.twitch.tv/oauth2/authorize?"));
    for scope in [
        "channel:bot",
        "channel:read:redemptions",
        "user:bot",
        "user:read:chat",
        "moderator:read:followers",
        "channel:read:subscriptions",
        "user:write:chat",
    ] {
        assert!(
            url.contains(&urlencoding::encode(scope).to_string()),
            "missing scope {scope}"
        );
    }
}
