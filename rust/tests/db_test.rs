use std::time::{SystemTime, UNIX_EPOCH};

use bot_twitch::db;
use bot_twitch::token::TokenResponse;
use bot_twitch::token_store::TokenStore;

mod common;

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

#[tokio::test]
async fn open_creates_tables() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let conn = db::open(&db.url).await.unwrap();
    let count: i64 = conn
        .query_one(
            "SELECT count(*) FROM pg_tables WHERE schemaname='public' \
             AND tablename IN ('commands','tokens')",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 2);
}

#[tokio::test]
async fn token_save_load_roundtrip_and_update() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let conn = db::open(&db.url).await.unwrap();
    let store = TokenStore::new(conn, "bot");
    assert!(store.load().await.unwrap().is_none());
    let t = TokenResponse {
        access_token: "a1".into(),
        expires_in: 3600,
        token_type: "bearer".into(),
        refresh_token: "r1".into(),
        last_updated: now(),
    };
    store.save(&t).await.unwrap();
    assert_eq!(store.load().await.unwrap().unwrap().access_token, "a1");
    let mut t2 = t.clone();
    t2.access_token = "a2".into();
    store.save(&t2).await.unwrap();
    assert_eq!(store.load().await.unwrap().unwrap().access_token, "a2");
}

#[tokio::test]
async fn import_json_if_absent_imports_once() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let json_path = dir.path().join("tokens.json");
    std::fs::write(
        &json_path,
        r#"{"access_token":"a","expires_in":3600,"token_type":"bearer","refresh_token":"r","last_updated":100.0}"#,
    )
    .unwrap();
    let conn = db::open(&db.url).await.unwrap();
    let store = TokenStore::new(conn, "bot");
    store.import_json_if_absent(&json_path).await.unwrap();
    let loaded = store.load().await.unwrap().unwrap();
    assert_eq!(loaded.access_token, "a");
    assert_eq!(loaded.last_updated, 100.0);
    store
        .save(&TokenResponse {
            access_token: "new".into(),
            expires_in: 10,
            token_type: "bearer".into(),
            refresh_token: "r".into(),
            last_updated: 200.0,
        })
        .await
        .unwrap();
    store.import_json_if_absent(&json_path).await.unwrap();
    assert_eq!(store.load().await.unwrap().unwrap().access_token, "new");
}

#[tokio::test]
async fn two_connections_can_write() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let c1 = db::open(&db.url).await.unwrap();
    let c2 = db::open(&db.url).await.unwrap();
    c1.execute(
        "INSERT INTO commands(name, body, updated_at) VALUES($1,$2,$3)",
        &[&"!a", &"x", &1i64],
    )
    .await
    .unwrap();
    c2.execute(
        "INSERT INTO commands(name, body, updated_at) VALUES($1,$2,$3)",
        &[&"!b", &"y", &2i64],
    )
    .await
    .unwrap();
    let count: i64 = c1
        .query_one("SELECT count(*) FROM commands", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 2);
}
