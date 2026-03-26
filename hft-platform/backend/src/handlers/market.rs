//! Market data handlers (WebSocket streaming, order book)

use axum::{
    extract::{State, WebSocketUpgrade},
    response::IntoResponse,
    Json,
};
use axum::extract::ws::{Message, WebSocket};
use futures::{sink::SinkExt, stream::StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::{
    handlers::ErrorResponse,
    models::order_book::{OrderBookSnapshot, PriceLevel},
    AppState,
};

/// Market data subscription request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscribeRequest {
    pub symbol: String,
}

/// Market data message
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MarketMessage {
    #[serde(rename = "snapshot")]
    Snapshot {
        data: OrderBookSnapshot,
    },
    #[serde(rename = "update")]
    Update {
        symbol: String,
        bids: Vec<PriceLevel>,
        asks: Vec<PriceLevel>,
        last_price: Option<f64>,
    },
    #[serde(rename = "trade")]
    Trade {
        symbol: String,
        price: f64,
        quantity: f64,
        side: String,
    },
    #[serde(rename = "error")]
    Error {
        message: String,
    },
}

/// Get order book snapshot
pub async fn get_orderbook(
    State(state): State<AppState>,
    symbol: String,
) -> Result<impl IntoResponse, ErrorResponse> {
    let order_book = state
        .order_books
        .get(&symbol)
        .ok_or_else(|| ErrorResponse::not_found(format!("Order book for {} not found", symbol)))?;

    let snapshot = order_book.get_snapshot(20); // Top 20 levels

    Ok(Json(snapshot))
}

/// Get ticker (last price, 24h change, volume)
pub async fn get_ticker(
    State(state): State<AppState>,
    symbol: String,
) -> Result<impl IntoResponse, ErrorResponse> {
    let order_book = state
        .order_books
        .get(&symbol)
        .ok_or_else(|| ErrorResponse::not_found(format!("Ticker for {} not found", symbol)))?;

    #[derive(Serialize)]
    struct Ticker {
        symbol: String,
        last_price: Option<f64>,
        volume_24h: f64,
        timestamp: chrono::DateTime<chrono::Utc>,
    }

    let ticker = Ticker {
        symbol: order_book.symbol.clone(),
        last_price: order_book.last_price,
        volume_24h: order_book.volume_24h,
        timestamp: order_book.last_update,
    };

    Ok(Json(ticker))
}

/// WebSocket handler for real-time market data
pub async fn market_stream(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

/// Handle WebSocket connection
async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();

    // Spawn task to send order book updates
    let mut send_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(tokio::time::Duration::from_millis(100));
        
        loop {
            interval.tick().await;
            
            // Send snapshots for all order books
            for order_book_ref in state.order_books.iter() {
                let snapshot = order_book_ref.value().get_snapshot(10);
                
                let msg = MarketMessage::Snapshot { data: snapshot };
                let json = serde_json::to_string(&msg).unwrap_or_default();
                
                if sender.send(Message::Text(json)).await.is_err() {
                    return;
                }
            }
        }
    });

    // Handle incoming messages
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            match msg {
                Message::Text(text) => {
                    // Handle subscription requests
                    if let Ok(req) = serde_json::from_str::<SubscribeRequest>(&text) {
                        tracing::info!("Client subscribed to {}", req.symbol);
                    }
                }
                Message::Close(_) => {
                    tracing::info!("Client disconnected");
                    return;
                }
                _ => {}
            }
        }
    });

    // Wait for either task to complete
    tokio::select! {
        _ = &mut send_task => {},
        _ = &mut recv_task => {},
    }
}

/// Get recent trades
pub async fn get_trades(
    State(state): State<AppState>,
    symbol: String,
    limit: Option<u32>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let limit = limit.unwrap_or(50);

    // Query recent trades from database
    let trades = sqlx::query!(
        r#"
        SELECT id, symbol, price, quantity, buyer_id, seller_id, timestamp
        FROM trades
        WHERE symbol = $1
        ORDER BY timestamp DESC
        LIMIT $2
        "#,
        symbol,
        limit as i64
    )
    .fetch_all(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?;

    let trade_list: Vec<serde_json::Value> = trades
        .into_iter()
        .map(|t| {
            serde_json::json!({
                "id": t.id,
                "symbol": t.symbol,
                "price": t.price,
                "quantity": t.quantity,
                "timestamp": t.timestamp
            })
        })
        .collect();

    Ok(Json(trade_list))
}
