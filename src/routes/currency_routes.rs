use crate::app_state::AppState;
use crate::controllers::{currency_controller, rate_controller};
use axum::{
    routing::{get, post},
    Router,
};

/// Public read-only routes — no authentication required.
pub fn public_routes() -> Router<AppState> {
    Router::new()
        .route("/currencies", get(currency_controller::list_currencies))
        .route("/rates", get(rate_controller::get_rate))
}

/// Protected routes — require a valid Keycloak Bearer token.
pub fn protected_routes() -> Router<AppState> {
    Router::new().route(
        "/currencies/sync",
        post(currency_controller::sync_currencies),
    )
}
