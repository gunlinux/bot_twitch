use std::path::Path;

use anyhow::Result;
use rusqlite::Connection as SqliteConnection;

use crate::db;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MigrationStats {
    pub commands: usize,
    pub tokens: usize,
}

pub async fn migrate_sqlite_to_postgres(
    sqlite_path: &Path,
    database_url: &str,
) -> Result<MigrationStats> {
    let sqlite =
        SqliteConnection::open_with_flags(sqlite_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let pg = db::open(database_url).await?;
    let mut stats = MigrationStats::default();

    {
        let mut stmt = sqlite.prepare("SELECT name, body, updated_at FROM commands")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (name, body, updated_at) = row?;
            pg.execute(
                "INSERT INTO commands(name, body, updated_at) VALUES($1, $2, $3) \
                 ON CONFLICT(name) DO UPDATE SET body=EXCLUDED.body, updated_at=EXCLUDED.updated_at",
                &[&name, &body, &updated_at],
            )
            .await?;
            stats.commands += 1;
        }
    }

    {
        let mut stmt = sqlite.prepare(
            "SELECT name, access_token, refresh_token, expires_in, token_type, last_updated \
             FROM tokens",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, f64>(5)?,
            ))
        })?;
        for row in rows {
            let (name, access_token, refresh_token, expires_in, token_type, last_updated) = row?;
            pg.execute(
                "INSERT INTO tokens(name, access_token, refresh_token, expires_in, token_type, last_updated) \
                 VALUES($1, $2, $3, $4, $5, $6) \
                 ON CONFLICT(name) DO UPDATE SET \
                   access_token=EXCLUDED.access_token, refresh_token=EXCLUDED.refresh_token, \
                   expires_in=EXCLUDED.expires_in, token_type=EXCLUDED.token_type, \
                   last_updated=EXCLUDED.last_updated",
                &[
                    &name,
                    &access_token,
                    &refresh_token,
                    &expires_in,
                    &token_type,
                    &last_updated,
                ],
            )
            .await?;
            stats.tokens += 1;
        }
    }

    Ok(stats)
}
