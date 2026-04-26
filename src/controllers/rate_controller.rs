use crate::app_state::AppState;
use crate::services::rate_service;
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::NaiveDate;
use redis::aio::ConnectionManager;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct RateQuery {
    pub date: String,
    pub from: String,
    pub to: String,
}

pub async fn get_rate(
    State(state): State<AppState>,
    State(mut cache): State<ConnectionManager>,
    Query(params): Query<RateQuery>,
) -> impl IntoResponse {
    let date = match NaiveDate::parse_from_str(&params.date, "%Y-%m-%d") {
        Ok(d) => d,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                axum::Json(serde_json::json!({
                    "success": false,
                    "error": "Invalid date format. Expected YYYY-MM-DD."
                })),
            )
                .into_response();
        }
    };

    if params.from.is_empty() || params.to.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({
                "success": false,
                "error": "Query parameters 'from' and 'to' are required."
            })),
        )
            .into_response();
    }

    // Same currency — rate is always 1.0
    if params.from == params.to {
        return (
            StatusCode::OK,
            axum::Json(serde_json::json!({
                "success": true,
                "data": {
                    "date": params.date,
                    "from": params.from,
                    "to": params.to,
                    "rate": 1.0
                }
            })),
        )
            .into_response();
    }

    match rate_service::get_rate(
        &state.pool,
        &state.http_client,
        &state.open_exchange_rates_app_id,
        &mut cache,
        date,
        &params.from,
        &params.to,
    )
    .await
    {
        Ok(rate) => (
            StatusCode::OK,
            axum::Json(serde_json::json!({ "success": true, "data": rate })),
        )
            .into_response(),
        Err(e) if e.to_string().contains("not found") => (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({ "success": false, "error": e.to_string() })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({
                "success": false,
                "error": format!("Failed to fetch rate: {}", e)
            })),
        )
            .into_response(),
    }
}
