use crate::models::currency::Currency;
use anyhow::Context;
use redis::aio::ConnectionManager;
use reqwest::Client;
use sqlx::MySqlPool;
use std::collections::HashMap;

const CACHE_KEY_CURRENCIES: &str = "currencies:all";

/// Fetch all currencies from cache / DB. If the DB table is empty, auto-sync from openexchangerates.org.
pub async fn list_currencies(
    pool: &MySqlPool,
    http_client: &Client,
    app_id: &str,
    cache: &mut ConnectionManager,
) -> anyhow::Result<Vec<Currency>> {
    // 1. Redis cache
    if let Some(cached) = crate::cache::get(cache, CACHE_KEY_CURRENCIES).await {
        if let Ok(currencies) = serde_json::from_str::<Vec<Currency>>(&cached) {
            return Ok(currencies);
        }
    }

    // 2. DB
    let existing: Vec<Currency> =
        sqlx::query_as::<_, Currency>("SELECT id, code, name FROM currencies ORDER BY code ASC")
            .fetch_all(pool)
            .await?;

    if !existing.is_empty() {
        if let Ok(json) = serde_json::to_string(&existing) {
            crate::cache::set(cache, CACHE_KEY_CURRENCIES, &json).await;
        }
        return Ok(existing);
    }

    // 3. Table is empty — seed from API
    sync_currencies(pool, http_client, app_id, cache).await?;

    let currencies =
        sqlx::query_as::<_, Currency>("SELECT id, code, name FROM currencies ORDER BY code ASC")
            .fetch_all(pool)
            .await?;

    if let Ok(json) = serde_json::to_string(&currencies) {
        crate::cache::set(cache, CACHE_KEY_CURRENCIES, &json).await;
    }

    Ok(currencies)
}

/// Fetch currency names from openexchangerates and upsert them into the DB.
/// Invalidates the currencies cache after a successful sync.
pub async fn sync_currencies(
    pool: &MySqlPool,
    http_client: &Client,
    app_id: &str,
    cache: &mut ConnectionManager,
) -> anyhow::Result<usize> {
    let url = format!(
        "https://openexchangerates.org/api/currencies.json?app_id={}",
        app_id
    );

    let raw: HashMap<String, String> = http_client
        .get(&url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(
                url = %url,
                error = %e,
                "Failed to reach openexchangerates.org currencies endpoint"
            );
            e
        })
        .context("Failed to fetch currencies from openexchangerates.org")?
        .error_for_status()
        .map_err(|e| {
            tracing::error!(
                url = %url,
                status = ?e.status(),
                error = %e,
                "openexchangerates.org currencies endpoint returned an error status"
            );
            e
        })
        .context("openexchangerates.org currencies endpoint returned error")?
        .json()
        .await
        .map_err(|e| {
            tracing::error!(
                url = %url,
                error = %e,
                "Failed to parse currencies JSON response"
            );
            e
        })
        .context("Failed to parse currencies JSON")?;

    let mut inserted = 0;
    for (code, name) in &raw {
        sqlx::query(
            "INSERT INTO currencies (code, name) VALUES (?, ?)
             ON DUPLICATE KEY UPDATE name = VALUES(name)",
        )
        .bind(code)
        .bind(name)
        .execute(pool)
        .await?;
        inserted += 1;
    }

    crate::cache::del(cache, CACHE_KEY_CURRENCIES).await;

    Ok(inserted)
}

/// Get a single currency by code from DB.
pub async fn get_currency_by_code(pool: &MySqlPool, code: &str) -> anyhow::Result<Currency> {
    sqlx::query_as::<_, Currency>("SELECT id, code, name FROM currencies WHERE code = ?")
        .bind(code)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Currency '{}' not found", code))
}
