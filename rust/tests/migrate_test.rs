use std::path::Path;

use bot_twitch::db;
use bot_twitch::migrate::migrate_sqlite_to_postgres;
use bot_twitch::token_store::TokenStore;

mod common;

fn create_old_sqlite(path: &Path) {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE commands (
            name TEXT PRIMARY KEY,
            body TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE tokens (
            name TEXT PRIMARY KEY,
            access_token TEXT NOT NULL,
            refresh_token TEXT NOT NULL DEFAULT '',
            expires_in INTEGER NOT NULL,
            token_type TEXT NOT NULL,
            last_updated REAL NOT NULL
        );
        INSERT INTO commands VALUES('!beer', 'beer body', 100);
        INSERT INTO commands VALUES('!src', 'sources', 200);
        INSERT INTO tokens VALUES('bot', 'access-1', 'refresh-1', 14400, 'bearer', 123.5);",
    )
    .unwrap();
}

#[tokio::test]
async fn migrates_sqlite_commands_and_tokens() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let sqlite_path = dir.path().join("old.db");
    create_old_sqlite(&sqlite_path);

    let stats = migrate_sqlite_to_postgres(&sqlite_path, &db.url)
        .await
        .unwrap();
    assert_eq!(stats.commands, 2);
    assert_eq!(stats.tokens, 1);

    let pg = db::open(&db.url).await.unwrap();
    let rows = pg
        .query("SELECT name, body FROM commands ORDER BY name", &[])
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<_, String>(0), "!beer");
    assert_eq!(rows[0].get::<_, String>(1), "beer body");

    let store = TokenStore::new(pg, "bot");
    let token = store.load().await.unwrap().unwrap();
    assert_eq!(token.access_token, "access-1");
    assert_eq!(token.refresh_token, "refresh-1");
    assert_eq!(token.expires_in, 14400);
    assert_eq!(token.last_updated, 123.5);

    // Re-running the migration is idempotent (upsert, no duplicate errors).
    let again = migrate_sqlite_to_postgres(&sqlite_path, &db.url)
        .await
        .unwrap();
    assert_eq!(again.commands, 2);
    assert_eq!(again.tokens, 1);
}
