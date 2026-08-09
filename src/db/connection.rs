use dotenv::dotenv;
use sqlx::mysql::MySqlPoolOptions;
use sqlx::MySqlPool;
use std::env;
use tokio::time::{sleep, Duration};

pub async fn get_pool() -> MySqlPool {
    dotenv().ok();

    let url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "mysql://fintrack:secret@localhost:3307/fintrack_currency".to_string());

    for attempt in 1..=6 {
        match MySqlPoolOptions::new()
            .max_connections(5)
            .connect(&url)
            .await
        {
            Ok(pool) => return pool,
            Err(err) if attempt < 6 => {
                tracing::warn!(attempt, error = %err, "Failed to connect to MySQL, retrying");
                sleep(Duration::from_secs(2)).await;
            }
            Err(err) => panic!("Failed to connect to MySQL after retries: {err}"),
        }
    }

    unreachable!()
}

pub async fn run_migrations(pool: &MySqlPool) {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .expect("Failed to run database migrations");
}
