use axum::middleware as mw;
use axum::Router;
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};

mod app_state;
mod cache;
mod controllers;
mod db;
mod middleware;
mod models;
mod routes;
mod services;

use app_state::AppState;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("currency_service=info".parse().unwrap()),
        )
        .init();

    let pool = db::get_pool().await;
    db::run_migrations(&pool).await;
    println!("Database migrations applied successfully");

    let cache = cache::create_connection_manager().await;
    println!("Redis cache connected");

    let keycloak_realm_url = std::env::var("KEYCLOAK_REALM_URL")
        .unwrap_or_else(|_| "http://keycloak:8080/realms/fintrack".to_string());

    let open_exchange_rates_app_id = std::env::var("OPEN_EXCHANGE_RATES_APP_ID")
        .expect("OPEN_EXCHANGE_RATES_APP_ID env var is required");

    let state = AppState {
        pool,
        cache,
        keycloak_realm_url,
        http_client: reqwest::Client::new(),
        jwks_cache: app_state::new_jwks_cache(),
        open_exchange_rates_app_id,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .merge(routes::currency_routes::public_routes())
        .merge(
            routes::currency_routes::protected_routes().route_layer(mw::from_fn_with_state(
                state.clone(),
                middleware::auth_middleware::validate_bearer_token,
            )),
        )
        .route(
            "/health",
            axum::routing::get(|| async { axum::Json(serde_json::json!({"status": "ok"})) }),
        )
        .layer(cors)
        .with_state(state);

    let listener = TcpListener::bind("0.0.0.0:3003")
        .await
        .expect("Failed to bind");

    println!("Currency service running on http://0.0.0.0:3003");
    axum::serve(listener, app).await.expect("Server error");
}
