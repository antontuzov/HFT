//! HFT Platform Backend
//! 
//! High-performance trading backend built with Axum, Tokio, and SQLx.
//! Implements WebSocket market data streaming, order matching, and JWT auth.

mod db;
mod handlers;
mod middleware;
mod models;
mod routes;

use anyhow::Result;
use axum::{
    routing::{get, post},
    Router,
};
use dashmap::DashMap;
use db::Database;
use middleware::{auth, cors, rate_limit};
use models::order_book::OrderBook;
use routes::{auth as auth_routes, market, order};
use sqlx::postgres::PgPoolOptions;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tower_http::{trace::TraceLayer, timeout::TimeoutLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// Application state shared across all handlers
#[derive(Clone)]
pub struct AppState {
    /// PostgreSQL connection pool
    pub db: Database,
    /// Redis connection for caching and pub/sub
    pub redis: Arc<redis::Client>,
    /// In-memory order books for ultra-low latency access
    /// Key: trading pair (e.g., "BTC/USD"), Value: OrderBook
    pub order_books: Arc<DashMap<String, OrderBook>>,
    /// JWT secret for token signing/verification
    pub jwt_secret: Arc<String>,
}

impl AppState {
    /// Create a new application state instance
    pub async fn new() -> Result<Self> {
        let database_url = std::env::var("DATABASE_URL")
            .expect("DATABASE_URL must be set");
        let redis_url = std::env::var("REDIS_URL")
            .expect("REDIS_URL must be set");
        let jwt_secret = std::env::var("JWT_SECRET")
            .unwrap_or_else(|_| "default_jwt_secret_change_me".to_string());

        // Initialize database connection pool
        let pool = PgPoolOptions::new()
            .max_connections(20)
            .min_connections(5)
            .acquire_timeout(Duration::from_secs(10))
            .connect(&database_url)
            .await?;

        let db = Database::new(pool);
        
        // Run migrations
        db.run_migrations().await?;

        // Initialize Redis client
        let redis = Arc::new(redis::Client::open(redis_url.as_str())?);

        // Initialize order books with default trading pairs
        let order_books = Arc::new(DashMap::new());
        order_books.insert("BTC/USD".to_string(), OrderBook::new("BTC/USD"));
        order_books.insert("ETH/USD".to_string(), OrderBook::new("ETH/USD"));
        order_books.insert("SOL/USD".to_string(), OrderBook::new("SOL/USD"));

        Ok(Self {
            db,
            redis,
            order_books,
            jwt_secret: Arc::new(jwt_secret),
        })
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize structured logging
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().json())
        .with(tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "hft_backend=info,tower_http=debug".into()))
        .init();

    tracing::info!("Starting HFT Backend server...");

    // Load environment variables
    dotenvy::dotenv().ok();

    // Initialize application state
    let state = AppState::new().await?;
    tracing::info!("Database and Redis connections established");

    // Build router with middleware
    let app = build_router(state);

    // Start server
    let port = std::env::var("SERVER_PORT").unwrap_or_else(|_| "8080".to_string());
    let addr: SocketAddr = format!("0.0.0.0:{}", port).parse()?;
    
    tracing::info!("Server listening on {}", addr);
    
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

/// Build the Axum router with all routes and middleware
fn build_router(state: AppState) -> Router {
    // API routes
    let api_routes = Router::new()
        .nest("/auth", auth_routes::router())
        .nest("/market", market::router())
        .nest("/order", order::router())
        .route("/health", get(handlers::health))
        .layer(auth::middleware(state.clone()))
        .layer(rate_limit::middleware())
        .layer(cors::middleware())
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::new(Duration::from_secs(30)))
        .with_state(state);

    Router::new()
        .nest("/api", api_routes)
        .route("/ws", get(handlers::websocket_handler))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_state_is_send_sync() {
        fn assert_send<T: Send + Sync>() {}
        assert_send::<AppState>();
    }
}
