use std::path::Path;

use bot_twitch::commands::{import_markdown, CommandRegistry};
use bot_twitch::db::{self, DbClient};
use bot_twitch::events::{FQueueEvent, FQueueMessage};
use bot_twitch::worker::handle_message;
use tempfile::tempdir;

mod common;

fn chat_msg(text: &str, user: &str) -> FQueueMessage {
    FQueueMessage {
        event: "CHANNEL_MESSAGE".into(),
        source: "retwitch_getter".into(),
        data: FQueueEvent {
            event_type: "CHANNEL_MESSAGE".into(),
            billing_system: None,
            user_name: Some(user.into()),
            amount: None,
            currency: None,
            message: Some(text.into()),
            event: None,
        },
    }
}

async fn setup(dir: &Path, database_url: &str) -> (DbClient, CommandRegistry) {
    let cmd_dir = dir.join("commands");
    std::fs::create_dir_all(&cmd_dir).unwrap();
    std::fs::write(cmd_dir.join("beer.md"), "beer body").unwrap();
    let conn = db::open(database_url).await.unwrap();
    import_markdown(&conn, &cmd_dir).await.unwrap();
    let reg = CommandRegistry::load(&conn).await.unwrap();
    (conn, reg)
}

#[tokio::test]
async fn chat_command_returns_reply_message() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempdir().unwrap();
    let (conn, mut reg) = setup(dir.path(), &db.url).await;
    let out = handle_message(
        &mut reg,
        &conn,
        &dir.path().join("commands"),
        &chat_msg("!beer", "Dave"),
        "gunlinux",
    )
    .await
    .unwrap();
    assert_eq!(out.event_type, "mssg");
    assert_eq!(out.message.as_deref(), Some("beer body"));
    assert!(out.user_name.is_none());
    assert!(out.amount.is_none());
}

#[tokio::test]
async fn unknown_chat_text_produces_no_reply() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempdir().unwrap();
    let (conn, mut reg) = setup(dir.path(), &db.url).await;
    let out = handle_message(
        &mut reg,
        &conn,
        &dir.path().join("commands"),
        &chat_msg("hello world", "Dave"),
        "gunlinux",
    )
    .await;
    assert!(out.is_none());
}

#[tokio::test]
async fn non_message_event_with_message_is_notified() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempdir().unwrap();
    let (conn, mut reg) = setup(dir.path(), &db.url).await;
    let msg = FQueueMessage {
        event: "CHANNEL_FOLLOW".into(),
        source: "retwitch_getter".into(),
        data: FQueueEvent {
            event_type: "CHANNEL_FOLLOW".into(),
            billing_system: None,
            user_name: Some("Carol".into()),
            amount: None,
            currency: None,
            message: Some("Carol followed channel".into()),
            event: None,
        },
    };
    let out = handle_message(
        &mut reg,
        &conn,
        &dir.path().join("commands"),
        &msg,
        "gunlinux",
    )
    .await
    .unwrap();
    assert_eq!(out.message.as_deref(), Some("Carol followed channel"));
}

#[tokio::test]
async fn admin_reset_reloads_markdown_only_for_admin() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempdir().unwrap();
    let (conn, mut reg) = setup(dir.path(), &db.url).await;
    let cmd_dir = dir.path().join("commands");
    std::fs::write(cmd_dir.join("src.md"), "sources").unwrap();

    let non_admin = handle_message(
        &mut reg,
        &conn,
        &cmd_dir,
        &chat_msg("$reset", "randomuser"),
        "gunlinux",
    )
    .await;
    assert!(non_admin.is_none());
    assert!(reg
        .run("!src", &bot_twitch::events::from_queue_text("u", "!src"))
        .await
        .is_none());

    let admin = handle_message(
        &mut reg,
        &conn,
        &cmd_dir,
        &chat_msg("$reset", "gunlinux"),
        "gunlinux",
    )
    .await;
    assert!(admin.is_none());
    assert_eq!(
        reg.run("!src", &bot_twitch::events::from_queue_text("u", "!src"))
            .await
            .as_deref(),
        Some("sources")
    );
}

#[tokio::test]
async fn unknown_event_type_with_message_is_not_forwarded() {
    let Some(db) = common::scratch_db().await else {
        return;
    };
    let dir = tempdir().unwrap();
    let (conn, mut reg) = setup(dir.path(), &db.url).await;
    let msg = FQueueMessage {
        event: "SOMETHING_FOREIGN".into(),
        source: "other".into(),
        data: FQueueEvent {
            event_type: "SOMETHING_FOREIGN".into(),
            billing_system: None,
            user_name: Some("x".into()),
            amount: None,
            currency: None,
            message: Some("should not appear in chat".into()),
            event: None,
        },
    };
    let out = handle_message(
        &mut reg,
        &conn,
        &dir.path().join("commands"),
        &msg,
        "gunlinux",
    )
    .await;
    assert!(out.is_none());
}
