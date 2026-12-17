use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use bot_twitch::db;
use bot_twitch::token::TokenResponse;
use bot_twitch::token_store::TokenStore;
use tempfile::tempdir;

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

#[test]
fn open_creates_tables_and_wal() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("bot.db");
    let conn = db::open(&path).unwrap();
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_lowercase(), "wal");
    let count: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('commands','tokens')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);
}

#[test]
fn token_save_load_roundtrip_and_update() {
    let dir = tempdir().unwrap();
    let conn = Arc::new(Mutex::new(db::open(&dir.path().join("bot.db")).unwrap()));
    let store = TokenStore::new(conn, "bot");
    assert!(store.load().unwrap().is_none());
    let t = TokenResponse {
        access_token: "a1".into(),
        expires_in: 3600,
        token_type: "bearer".into(),
        refresh_token: "r1".into(),
        last_updated: now(),
    };
    store.save(&t).unwrap();
    assert_eq!(store.load().unwrap().unwrap().access_token, "a1");
    let mut t2 = t.clone();
    t2.access_token = "a2".into();
    store.save(&t2).unwrap();
    assert_eq!(store.load().unwrap().unwrap().access_token, "a2");
}

#[test]
fn import_json_if_absent_imports_once() {
    let dir = tempdir().unwrap();
    let json_path = dir.path().join("tokens.json");
    std::fs::write(
        &json_path,
        r#"{"access_token":"a","expires_in":3600,"token_type":"bearer","refresh_token":"r","last_updated":100.0}"#,
    )
    .unwrap();
    let conn = Arc::new(Mutex::new(db::open(&dir.path().join("bot.db")).unwrap()));
    let store = TokenStore::new(conn, "bot");
    store.import_json_if_absent(&json_path).unwrap();
    let loaded = store.load().unwrap().unwrap();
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
        .unwrap();
    store.import_json_if_absent(&json_path).unwrap();
    assert_eq!(store.load().unwrap().unwrap().access_token, "new");
}

#[test]
fn two_connections_can_write() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("bot.db");
    let c1 = db::open(&path).unwrap();
    let c2 = db::open(&path).unwrap();
    c1.execute(
        "INSERT INTO commands(name, body, updated_at) VALUES('!a','x',1)",
        [],
    )
    .unwrap();
    c2.execute(
        "INSERT INTO commands(name, body, updated_at) VALUES('!b','y',2)",
        [],
    )
    .unwrap();
    let count: i64 = c1
        .query_row("SELECT count(*) FROM commands", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 2);
}
