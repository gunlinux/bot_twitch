use std::ops::Deref;
use std::sync::Arc;

use tokio_postgres::{Client, NoTls};

#[derive(Clone)]
pub struct DbClient(Arc<Client>);

impl Deref for DbClient {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.0
    }
}

pub async fn open(database_url: &str) -> Result<DbClient, tokio_postgres::Error> {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls).await?;
    tokio::spawn(async move {
        if let Err(e) = connection.await {
            tracing::warn!("postgres connection closed: {e}");
        }
    });
    let client = DbClient(Arc::new(client));
    migrate(&client).await?;
    Ok(client)
}

pub async fn migrate(conn: &Client) -> Result<(), tokio_postgres::Error> {
    conn.batch_execute(
        "CREATE TABLE IF NOT EXISTS commands (
            name TEXT PRIMARY KEY,
            body TEXT NOT NULL,
            updated_at BIGINT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS tokens (
            name TEXT PRIMARY KEY,
            access_token TEXT NOT NULL,
            refresh_token TEXT NOT NULL DEFAULT '',
            expires_in BIGINT NOT NULL,
            token_type TEXT NOT NULL,
            last_updated DOUBLE PRECISION NOT NULL
        );",
    )
    .await
}
