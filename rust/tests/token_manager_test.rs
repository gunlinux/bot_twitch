use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use bot_twitch::db;
use bot_twitch::token::{TokenError, TokenManager, TokenRefresher, TokenResponse};
use bot_twitch::token_store::TokenStore;

mod common;

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

#[derive(Clone)]
struct FakeAuth {
    calls: Arc<Mutex<u32>>,
}

impl TokenRefresher for FakeAuth {
    fn client_id(&self) -> &str {
        "cid"
    }

    async fn refresh_token(&self, _token: &TokenResponse) -> Result<TokenResponse, TokenError> {
        *self.calls.lock().unwrap() += 1;
        Ok(TokenResponse {
            access_token: "fresh".into(),
            expires_in: 100_000,
            token_type: "bearer".into(),
            refresh_token: "r2".into(),
            last_updated: now(),
        })
    }
}

#[tokio::test]
async fn refreshes_when_close_to_expiry_and_persists() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let conn = db::open(&db.url).await.unwrap();
    let store = TokenStore::new(conn, "bot");
    store
        .save(&TokenResponse {
            access_token: "old".into(),
            expires_in: 100_000,
            token_type: "bearer".into(),
            refresh_token: "r1".into(),
            last_updated: now() - 95_000.0,
        })
        .await
        .unwrap();
    let auth = FakeAuth {
        calls: Arc::new(Mutex::new(0)),
    };
    let mut manager = TokenManager::new(store.clone(), auth.clone());
    manager.load_real_token().await.unwrap();
    assert_eq!(manager.get_access_token().await.unwrap(), "fresh");
    assert_eq!(*auth.calls.lock().unwrap(), 1);
    assert_eq!(store.load().await.unwrap().unwrap().access_token, "fresh");

    assert_eq!(manager.get_access_token().await.unwrap(), "fresh");
    assert_eq!(*auth.calls.lock().unwrap(), 1);
}

#[tokio::test]
async fn keeps_token_when_not_close_to_expiry() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let conn = db::open(&db.url).await.unwrap();
    let store = TokenStore::new(conn, "bot");
    store
        .save(&TokenResponse {
            access_token: "good".into(),
            expires_in: 100_000,
            token_type: "bearer".into(),
            refresh_token: "r1".into(),
            last_updated: now(),
        })
        .await
        .unwrap();
    let auth = FakeAuth {
        calls: Arc::new(Mutex::new(0)),
    };
    let mut manager = TokenManager::new(store.clone(), auth.clone());
    manager.load_real_token().await.unwrap();
    assert_eq!(manager.get_access_token().await.unwrap(), "good");
    assert_eq!(*auth.calls.lock().unwrap(), 0);
}
