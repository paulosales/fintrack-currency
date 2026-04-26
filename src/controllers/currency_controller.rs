use crate::app_state::AppState;
use crate::services::currency_service;
use axum::{extract::State, http::StatusCode, response::IntoResponse};
use redis::aio::ConnectionManager;

pub async fn list_currencies(
    State(state): State<AppState>,
    State(mut cache): State<ConnectionManager>,
) -> impl IntoResponse {
    match currency_service::list_currencies(
        &state.pool,
        &state.http_client,
        &state.open_exchange_rates_app_id,
        &mut cache,
    )
    .await
    {
        Ok(currencies) => {
            let count = currencies.len();
            (
                StatusCode::OK,
                axum::Json(serde_json::json!({
                    "success": true,
                    "data": currencies,
                    "count": count
                })),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({
                "success": false,
                "error": format!("Failed to fetch currencies: {}", e)
            })),
        )
            .into_response(),
    }
}

pub async fn sync_currencies(
    State(state): State<AppState>,
    State(mut cache): State<ConnectionManager>,
) -> impl IntoResponse {
    match currency_service::sync_currencies(
        &state.pool,
        &state.http_client,
        &state.open_exchange_rates_app_id,
        &mut cache,
    )
    .await
    {
        Ok(count) => (
            StatusCode::OK,
            axum::Json(serde_json::json!({
                "success": true,
                "message": format!("Synced {} currencies", count)
            })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({
                "success": false,
                "error": format!("Sync failed: {}", e)
            })),
        )
            .into_response(),
    }
}
