//! Market data routes

use axum::{
    extract::{Path, Query, State, WebSocketUpgrade},
    routing::get,
    Router,
};
use serde::Deserialize;

use crate::{
    handlers::market::{get_orderbook, get_ticker, get_trades, market_stream},
    AppState,
};

/// Create market data router
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/stream", get(market_stream_handler))
        .route("/orderbook/:symbol", get(orderbook_handler))
        .route("/ticker/:symbol", get(ticker_handler))
        .route("/trades/:symbol", get(trades_handler))
}

/// WebSocket upgrade handler
async fn market_stream_handler(
    ws: WebSocketUpgrade,
    state: State<AppState>,
) -> impl axum::response::IntoResponse {
    market_stream(ws, state).await
}

/// Order book handler
async fn orderbook_handler(
    Path(symbol): Path<String>,
    state: State<AppState>,
) -> impl axum::response::IntoResponse {
    get_orderbook(state, symbol).await
}

/// Ticker handler
async fn ticker_handler(
    Path(symbol): Path<String>,
    state: State<AppState>,
) -> impl axum::response::IntoResponse {
    get_ticker(state, symbol).await
}

/// Trades handler
async fn trades_handler(
    Path(symbol): Path<String>,
    Query(params): Query<TradesQuery>,
    state: State<AppState>,
) -> impl axum::response::IntoResponse {
    get_trades(state, symbol, params.limit).await
}

#[derive(Debug, Deserialize)]
struct TradesQuery {
    limit: Option<u32>,
}
