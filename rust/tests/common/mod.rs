#![allow(dead_code)]

use tokio_postgres::NoTls;

pub struct TestDb {
    pub url: String,
    admin_url: String,
    name: String,
}

fn with_db(base: &str, db: &str) -> String {
    let mut url = url::Url::parse(base).expect("parse TEST_DATABASE_URL");
    url.set_path(&format!("/{db}"));
    url.to_string()
}

/// Creates a fresh scratch PostgreSQL database from TEST_DATABASE_URL.
/// Returns None when TEST_DATABASE_URL is not set (tests skip).
pub async fn scratch_db() -> Option<TestDb> {
    let base = std::env::var("TEST_DATABASE_URL").ok()?;
    let (admin, connection) = tokio_postgres::connect(&base, NoTls)
        .await
        .expect("connect admin database");
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let name = format!("bot_twitch_test_{:032x}", rand::random::<u128>());
    admin
        .batch_execute(&format!("CREATE DATABASE \"{name}\""))
        .await
        .expect("create scratch database");
    drop(admin);
    let url = with_db(&base, &name);
    Some(TestDb {
        url,
        admin_url: base,
        name,
    })
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let admin_url = self.admin_url.clone();
        let name = self.name.clone();
        let _ = std::thread::spawn(move || {
            if let Ok(mut admin) = postgres::Client::connect(&admin_url, postgres::NoTls) {
                let _ = admin
                    .batch_execute(&format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)"));
            }
        })
        .join();
    }
}
