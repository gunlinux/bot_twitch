use bot_twitch::db;
use bot_twitch::token::TokenResponse;
use bot_twitch::token_store::{import_token_files, TokenStore};

mod common;

#[tokio::test]
async fn import_json_overwrites_existing_row() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let conn = db::open(&db.url).await.unwrap();
    let store = TokenStore::new(conn, "bot");
    store
        .save(&TokenResponse {
            access_token: "old".into(),
            expires_in: 100,
            token_type: "bearer".into(),
            refresh_token: "oldr".into(),
            last_updated: 1.0,
        })
        .await
        .unwrap();
    let file = dir.path().join("tokens.json");
    std::fs::write(
        &file,
        r#"{"access_token":"fromfile","expires_in":14400,"token_type":"bearer","refresh_token":"newr","last_updated":123.0}"#,
    )
    .unwrap();
    assert!(store.import_json(&file).await.unwrap());
    let loaded = store.load().await.unwrap().unwrap();
    assert_eq!(loaded.access_token, "fromfile");
    assert_eq!(loaded.refresh_token, "newr");
    assert_eq!(loaded.last_updated, 123.0);
}

#[tokio::test]
async fn import_token_files_imports_both_and_skips_missing() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let bot_file = dir.path().join("tokens.json");
    std::fs::write(
        &bot_file,
        r#"{"access_token":"bot-tok","expires_in":14400,"token_type":"bearer","refresh_token":"br","last_updated":10.0}"#,
    )
    .unwrap();
    let channel_file = dir.path().join("missing.json");
    let out = import_token_files(&db.url, &bot_file, &channel_file)
        .await
        .unwrap();
    assert!(out.bot);
    assert!(!out.channel);

    let conn = db::open(&db.url).await.unwrap();
    let bot = TokenStore::new(conn.clone(), "bot")
        .load()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(bot.access_token, "bot-tok");
    assert!(TokenStore::new(conn, "channel")
        .load()
        .await
        .unwrap()
        .is_none());
}
