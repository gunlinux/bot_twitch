use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use tokio_postgres::Client;

use crate::auf::auf;
use crate::events::RetwitchEvent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandKind {
    Static(String),
    Auf,
    AdminReload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntry {
    pub name: String,
    pub kind: CommandKind,
}

pub struct CommandRegistry {
    entries: Vec<CommandEntry>,
}

impl CommandRegistry {
    pub async fn load(conn: &Client) -> Result<Self> {
        let mut entries = Vec::new();
        entries.push(CommandEntry {
            name: "$reset".into(),
            kind: CommandKind::AdminReload,
        });
        entries.push(CommandEntry {
            name: "$reload".into(),
            kind: CommandKind::AdminReload,
        });
        for name in ["ауф", "gunlinAuf", "awoo", "auf"] {
            entries.push(CommandEntry {
                name: name.to_string(),
                kind: CommandKind::Auf,
            });
            entries.push(CommandEntry {
                name: format!("!{name}"),
                kind: CommandKind::Auf,
            });
        }
        let rows = conn
            .query(
                "SELECT name, body FROM commands ORDER BY updated_at, name",
                &[],
            )
            .await?;
        for row in rows {
            entries.push(CommandEntry {
                name: row.get(0),
                kind: CommandKind::Static(row.get(1)),
            });
        }
        Ok(Self { entries })
    }

    pub async fn reload(&mut self, conn: &Client) -> Result<()> {
        *self = Self::load(conn).await?;
        Ok(())
    }

    pub fn get_command(&self, message: &str) -> Option<&CommandEntry> {
        let lower = message.to_lowercase();
        self.entries
            .iter()
            .find(|e| lower.starts_with(&e.name.to_lowercase()))
    }

    pub async fn run(&self, message: &str, event: &RetwitchEvent) -> Option<String> {
        if message.is_empty() {
            return None;
        }
        let entry = self.get_command(message)?;
        match &entry.kind {
            CommandKind::Static(body) => Some(body.clone()),
            CommandKind::Auf => Some(auf(event)),
            CommandKind::AdminReload => None,
        }
    }
}

pub async fn import_markdown(conn: &Client, dir: &Path) -> Result<usize> {
    let mut count = 0;
    if !dir.exists() {
        return Ok(0);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let body = std::fs::read_to_string(&path)?;
        conn.execute(
            "INSERT INTO commands(name, body, updated_at) VALUES($1, $2, $3) \
             ON CONFLICT(name) DO UPDATE SET body=EXCLUDED.body, updated_at=EXCLUDED.updated_at",
            &[&format!("!{stem}"), &body, &now],
        )
        .await?;
        count += 1;
    }
    Ok(count)
}
