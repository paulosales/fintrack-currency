use crate::models::exchange_rate::RateResponse;
use crate::services::currency_service::get_currency_by_code;
use anyhow::Context;
use chrono::NaiveDate;
use redis::aio::ConnectionManager;
use reqwest::Client;
use serde::Deserialize;
use sqlx::MySqlPool;
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
struct LatestRatesResponse {
    rates: HashMap<String, f64>,
}

fn rate_cache_key(date: NaiveDate, from: &str, to: &str) -> String {
    format!("rate:{}:{}:{}", date.format("%Y-%m-%d"), from, to)
}

/// Get exchange rate between `from` and `to` on `date`.
/// Check Redis first, then DB. If neither has it, fetch from openexchangerates.org,
/// store in DB, and cache the result in Redis.
pub async fn get_rate(
    pool: &MySqlPool,
    http_client: &Client,
    app_id: &str,
    cache: &mut ConnectionManager,
    date: NaiveDate,
    from: &str,
    to: &str,
) -> anyhow::Result<RateResponse> {
    let key = rate_cache_key(date, from, to);

    // 1. Redis cache
    if let Some(cached) = crate::cache::get(cache, &key).await {
        if let Ok(rate) = serde_json::from_str::<RateResponse>(&cached) {
            return Ok(rate);
        }
    }

    // 2. DB cache
    if let Some(rate) = find_rate_in_db(pool, date, from, to).await? {
        if let Ok(json) = serde_json::to_string(&rate) {
            crate::cache::set(cache, &key, &json).await;
        }
        return Ok(rate);
    }

    // 3. Fetch from API and store in DB
    fetch_and_store_rates(pool, http_client, app_id, date, from).await?;

    // 4. Retry from DB and populate Redis
    let rate = find_rate_in_db(pool, date, from, to)
        .await?
        .ok_or_else(|| {
            anyhow::anyhow!("Rate for {}/{} on {} not found after sync", from, to, date)
        })?;

    if let Ok(json) = serde_json::to_string(&rate) {
        crate::cache::set(cache, &key, &json).await;
    }

    Ok(rate)
}

async fn find_rate_in_db(
    pool: &MySqlPool,
    date: NaiveDate,
    from: &str,
    to: &str,
) -> anyhow::Result<Option<RateResponse>> {
    let rate: Option<f64> = sqlx::query_scalar(
        r#"
        SELECT r.rate
        FROM daily_currency_rates r
        JOIN currencies src ON src.id = r.source_currency_id
        JOIN currencies tgt ON tgt.id = r.target_currency_id
        WHERE r.date = ? AND src.code = ? AND tgt.code = ?
        "#,
    )
    .bind(date)
    .bind(from)
    .bind(to)
    .fetch_optional(pool)
    .await?;

    Ok(rate.map(|r| RateResponse {
        date,
        from: from.to_string(),
        to: to.to_string(),
        rate: r,
    }))
}

/// Fetch historical rates from openexchangerates for a given date and store all
/// combinations relative to `base_currency`.
/// API: GET /api/historical/{date}.json?app_id={}&base=USD
/// We always fetch USD-base rates, then compute cross-rates on demand.
async fn fetch_and_store_rates(
    pool: &MySqlPool,
    http_client: &Client,
    app_id: &str,
    date: NaiveDate,
    _from: &str, // kept for context; we fetch all USD-based rates
) -> anyhow::Result<()> {
    let date_str = date.format("%Y-%m-%d").to_string();
    let url = format!(
        "https://openexchangerates.org/api/historical/{}.json?app_id={}&base=USD",
        date_str, app_id
    );

    let response: LatestRatesResponse = http_client
        .get(&url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(
                url = %url,
                error = %e,
                "Failed to reach openexchangerates.org historical endpoint"
            );
            e
        })
        .context("Failed to fetch historical rates")?
        .error_for_status()
        .map_err(|e| {
            tracing::error!(
                url = %url,
                status = ?e.status(),
                error = %e,
                "openexchangerates.org historical endpoint returned an error status"
            );
            e
        })
        .context("openexchangerates.org historical endpoint returned error")?
        .json()
        .await
        .map_err(|e| {
            tracing::error!(
                url = %url,
                error = %e,
                "Failed to parse historical rates JSON response"
            );
            e
        })
        .context("Failed to parse rates JSON")?;

    let rates = &response.rates;

    // Get USD currency id as base
    let usd = get_currency_by_code(pool, "USD").await?;

    // Insert USD-based rates (USD → X)
    for (target_code, &rate_usd_to_target) in rates {
        let target = match get_currency_by_code(pool, target_code).await {
            Ok(c) => c,
            Err(_) => {
                // Currency not seeded yet; skip
                continue;
            }
        };

        // USD → target
        sqlx::query(
            "INSERT INTO daily_currency_rates (date, source_currency_id, target_currency_id, rate)
             VALUES (?, ?, ?, ?)
             ON DUPLICATE KEY UPDATE rate = VALUES(rate)",
        )
        .bind(date)
        .bind(usd.id)
        .bind(target.id)
        .bind(rate_usd_to_target)
        .execute(pool)
        .await?;

        // target → USD
        if rate_usd_to_target != 0.0 {
            sqlx::query(
                "INSERT INTO daily_currency_rates (date, source_currency_id, target_currency_id, rate)
                 VALUES (?, ?, ?, ?)
                 ON DUPLICATE KEY UPDATE rate = VALUES(rate)",
            )
            .bind(date)
            .bind(target.id)
            .bind(usd.id)
            .bind(1.0 / rate_usd_to_target)
            .execute(pool)
            .await?;
        }
    }

    // Compute and store cross-rates for all from/to pairs
    // rate(A→B) = rates[B] / rates[A]  (where rates are USD-based)
    let pairs: Vec<(String, f64)> = rates.iter().map(|(k, v)| (k.clone(), *v)).collect();
    for (src_code, rate_src) in &pairs {
        if *rate_src == 0.0 {
            continue;
        }
        let src = match get_currency_by_code(pool, src_code).await {
            Ok(c) => c,
            Err(_) => continue,
        };
        for (tgt_code, rate_tgt) in &pairs {
            if src_code == tgt_code {
                continue;
            }
            let tgt = match get_currency_by_code(pool, tgt_code).await {
                Ok(c) => c,
                Err(_) => continue,
            };
            let cross_rate = rate_tgt / rate_src;
            sqlx::query(
                "INSERT INTO daily_currency_rates (date, source_currency_id, target_currency_id, rate)
                 VALUES (?, ?, ?, ?)
                 ON DUPLICATE KEY UPDATE rate = VALUES(rate)",
            )
            .bind(date)
            .bind(src.id)
            .bind(tgt.id)
            .bind(cross_rate)
            .execute(pool)
            .await?;
        }
    }

    Ok(())
}
