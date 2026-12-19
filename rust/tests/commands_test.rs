use bot_twitch::commands::{import_markdown, CommandKind, CommandRegistry};
use bot_twitch::db;
use bot_twitch::events::create_event_from_subevent;
use serde_json::json;
use tempfile::tempdir;

mod common;

fn test_event() -> bot_twitch::events::RetwitchEvent {
    create_event_from_subevent(&json!({
        "metadata": {"subscription_type": "channel.chat.message"},
        "payload": {"event": {
            "chatter_user_id": "u1",
            "chatter_user_login": "l",
            "chatter_user_name": "Dave",
            "message": {"text": "!beer"}
        }}
    }))
    .unwrap()
}

#[tokio::test]
async fn markdown_import_creates_and_updates_commands() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempdir().unwrap();
    let cmd_dir = dir.path().join("commands");
    std::fs::create_dir_all(&cmd_dir).unwrap();
    std::fs::write(cmd_dir.join("beer.md"), "beer body").unwrap();
    std::fs::write(cmd_dir.join("readme.txt"), "ignored").unwrap();
    let conn = db::open(&db.url).await.unwrap();
    let n = import_markdown(&conn, &cmd_dir).await.unwrap();
    assert_eq!(n, 1);
    let row = conn
        .query_one("SELECT body FROM commands WHERE name='!beer'", &[])
        .await
        .unwrap();
    let body: String = row.get(0);
    assert_eq!(body, "beer body");

    std::fs::write(cmd_dir.join("beer.md"), "updated body").unwrap();
    std::fs::write(cmd_dir.join("dotfiles.md"), "dots").unwrap();
    import_markdown(&conn, &cmd_dir).await.unwrap();
    let body: String = conn
        .query_one("SELECT body FROM commands WHERE name='!beer'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(body, "updated body");
    let count: i64 = conn
        .query_one("SELECT count(*) FROM commands", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 2);
}

#[tokio::test]
async fn registry_matches_case_insensitively_and_returns_body() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempdir().unwrap();
    let cmd_dir = dir.path().join("commands");
    std::fs::create_dir_all(&cmd_dir).unwrap();
    std::fs::write(cmd_dir.join("beer.md"), "beer body").unwrap();
    let conn = db::open(&db.url).await.unwrap();
    import_markdown(&conn, &cmd_dir).await.unwrap();
    let reg = CommandRegistry::load(&conn).await.unwrap();
    assert_eq!(
        reg.run("!beer", &test_event()).await.as_deref(),
        Some("beer body")
    );
    assert_eq!(
        reg.run("!Beer", &test_event()).await.as_deref(),
        Some("beer body")
    );
    assert_eq!(reg.run("hello there", &test_event()).await, None);
    assert_eq!(reg.run("", &test_event()).await, None);
}

#[tokio::test]
async fn static_auf_command_generates_song() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let conn = db::open(&db.url).await.unwrap();
    let reg = CommandRegistry::load(&conn).await.unwrap();
    let out = reg.run("!ауф", &test_event()).await.unwrap();
    assert!(out.starts_with("@Dave Воистину "), "got {out}");
    let rest = out.strip_prefix("@Dave Воистину ").unwrap();
    let parts: Vec<&str> = rest.split(' ').collect();
    assert!((6..=12).contains(&parts.len()), "len {}", parts.len());
    assert!(parts
        .iter()
        .all(|p| ["AWOO", "AUF", "gunlinAuf"].contains(p)));
}

#[tokio::test]
async fn admin_commands_are_registered() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let conn = db::open(&db.url).await.unwrap();
    let reg = CommandRegistry::load(&conn).await.unwrap();
    for name in ["$reset", "$reload"] {
        let entry = reg.get_command(name).expect("admin command registered");
        assert!(matches!(entry.kind, CommandKind::AdminReload));
    }
}

#[tokio::test]
async fn reload_picks_up_new_markdown_file() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempdir().unwrap();
    let cmd_dir = dir.path().join("commands");
    std::fs::create_dir_all(&cmd_dir).unwrap();
    std::fs::write(cmd_dir.join("beer.md"), "beer body").unwrap();
    let conn = db::open(&db.url).await.unwrap();
    import_markdown(&conn, &cmd_dir).await.unwrap();
    let mut reg = CommandRegistry::load(&conn).await.unwrap();
    assert!(reg.run("!src", &test_event()).await.is_none());
    std::fs::write(cmd_dir.join("src.md"), "sources").unwrap();
    import_markdown(&conn, &cmd_dir).await.unwrap();
    reg.reload(&conn).await.unwrap();
    assert_eq!(
        reg.run("!src", &test_event()).await.as_deref(),
        Some("sources")
    );
}
