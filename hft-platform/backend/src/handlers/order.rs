//! Order handlers (place, cancel, get orders)

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use uuid::Uuid;
use validator::Validate;

use crate::{
    handlers::ErrorResponse,
    models::{
        order::{CancelOrderRequest, OrderHistoryFilter, OrderResponse, PlaceOrderRequest},
        order_book::{OrderBookEntry, OrderSide, OrderStatus, OrderType, Trade},
    },
    AppState,
};

/// Place a new order
pub async fn place_order(
    State(state): State<AppState>,
    user_id: Uuid,
    Json(req): Json<PlaceOrderRequest>,
) -> Result<impl IntoResponse, ErrorResponse> {
    // Validate input
    if let Err(e) = req.validate() {
        return Err(ErrorResponse::bad_request(e.to_string()));
    }

    // Get or create order book
    let order_book = state
        .order_books
        .entry(req.symbol.clone())
        .or_insert_with(|| crate::models::order_book::OrderBook::new(&req.symbol))
        .clone();

    // Create order entry
    let order_id = Uuid::new_v4();
    let order_entry = OrderBookEntry {
        order_id,
        user_id,
        price: req.price,
        quantity: req.quantity,
        filled_quantity: 0.0,
        side: req.side,
        timestamp: chrono::Utc::now(),
    };

    // Check user balance/holdings
    let user = sqlx::query!(
        "SELECT balance FROM users WHERE id = $1",
        user_id
    )
    .fetch_optional(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?
    .ok_or_else(|| ErrorResponse::not_found("User not found"))?;

    // For market orders, execute immediately
    if req.order_type == OrderType::Market {
        // Match the order
        let trades = order_book.match_order(&order_entry);
        
        // Process trades
        let mut total_filled = 0.0;
        let mut total_value = 0.0;
        
        for trade in &trades {
            total_filled += trade.quantity;
            total_value += trade.price * trade.quantity;
            
            // Record trade in database
            record_trade(&state, trade).await?;
        }

        // Update user balance
        match req.side {
            OrderSide::Buy => {
                // Deduct from balance
                let new_balance = user.balance - total_value;
                if new_balance < 0.0 {
                    return Err(ErrorResponse::bad_request("Insufficient balance"));
                }
                
                sqlx::query!(
                    "UPDATE users SET balance = $1 WHERE id = $2",
                    new_balance,
                    user_id
                )
                .execute(state.db.pool())
                .await
                .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?;
            }
            OrderSide::Sell => {
                // Add to balance
                sqlx::query!(
                    "UPDATE users SET balance = balance + $1 WHERE id = $2",
                    total_value,
                    user_id
                )
                .execute(state.db.pool())
                .await
                .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?;
            }
        }

        // Record order
        let status = if total_filled >= req.quantity {
            OrderStatus::Filled
        } else if total_filled > 0.0 {
            OrderStatus::PartiallyFilled
        } else {
            OrderStatus::Rejected
        };

        record_order(&state, &order_entry, status, total_filled).await?;

        let response = OrderResponse {
            id: order_id,
            user_id,
            symbol: req.symbol,
            price: req.price,
            quantity: req.quantity,
            filled_quantity: total_filled,
            side: req.side.as_str().to_string(),
            order_type: "MARKET".to_string(),
            status: format!("{:?}", status),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };

        return Ok((StatusCode::OK, Json(response)));
    }

    // For limit orders, add to order book
    order_book.add_order(order_entry);

    // Record order in database
    record_order(&state, &order_entry, OrderStatus::Pending, 0.0).await?;

    let response = OrderResponse {
        id: order_id,
        user_id,
        symbol: req.symbol,
        price: req.price,
        quantity: req.quantity,
        filled_quantity: 0.0,
        side: req.side.as_str().to_string(),
        order_type: "LIMIT".to_string(),
        status: "PENDING".to_string(),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    };

    Ok((StatusCode::CREATED, Json(response)))
}

/// Cancel an order
pub async fn cancel_order(
    State(state): State<AppState>,
    user_id: Uuid,
    Path(order_id): Path<Uuid>,
) -> Result<impl IntoResponse, ErrorResponse> {
    // Find and remove order from order book
    let mut cancelled = false;
    
    for order_book in state.order_books.iter() {
        if let Some(entry) = order_book.value().remove_order(&order_id) {
            if entry.user_id == user_id {
                cancelled = true;
                break;
            }
        }
    }

    if !cancelled {
        return Err(ErrorResponse::not_found("Order not found or already filled"));
    }

    // Update order status in database
    sqlx::query!(
        "UPDATE orders SET status = $1, updated_at = $2 WHERE id = $3",
        "CANCELLED",
        chrono::Utc::now(),
        order_id
    )
    .execute(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?;

    Ok(Json(serde_json::json!({
        "order_id": order_id,
        "status": "CANCELLED"
    })))
}

/// Get order by ID
pub async fn get_order(
    State(state): State<AppState>,
    user_id: Uuid,
    Path(order_id): Path<Uuid>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let order = sqlx::query!(
        r#"
        SELECT id, user_id, symbol, price, quantity, filled_quantity, side, order_type, status, created_at, updated_at
        FROM orders
        WHERE id = $1 AND user_id = $2
        "#,
        order_id,
        user_id
    )
    .fetch_optional(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?
    .ok_or_else(|| ErrorResponse::not_found("Order not found"))?;

    let response = OrderResponse {
        id: order.id,
        user_id: order.user_id,
        symbol: order.symbol,
        price: order.price,
        quantity: order.quantity,
        filled_quantity: order.filled_quantity,
        side: order.side,
        order_type: order.order_type,
        status: order.status,
        created_at: order.created_at,
        updated_at: order.updated_at,
    };

    Ok(Json(response))
}

/// Get user's order history
pub async fn get_order_history(
    State(state): State<AppState>,
    user_id: Uuid,
    Query(filter): Query<OrderHistoryFilter>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let limit = filter.limit.unwrap_or(50) as i64;

    let mut query = r#"
        SELECT id, user_id, symbol, price, quantity, filled_quantity, side, order_type, status, created_at, updated_at
        FROM orders
        WHERE user_id = $1
    "#
    .to_string();

    let mut params: Vec<&(dyn sqlx::Encode<sqlx::Postgres> + Send + Sync)> = vec![&user_id];
    let mut param_count = 1;

    if let Some(symbol) = &filter.symbol {
        param_count += 1;
        query.push_str(&format!(" AND symbol = ${}", param_count));
        params.push(symbol);
    }

    if let Some(status) = &filter.status {
        param_count += 1;
        query.push_str(&format!(" AND status = ${}", param_count));
        params.push(status);
    }

    query.push_str(&format!(" ORDER BY created_at DESC LIMIT ${}", param_count + 1));
    params.push(&limit);

    let orders = sqlx::query_as_with::<_, OrderResponse, _>(&query, params)
        .fetch_all(state.db.pool())
        .await
        .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?;

    Ok(Json(orders))
}

/// Get user's open orders
pub async fn get_open_orders(
    State(state): State<AppState>,
    user_id: Uuid,
) -> Result<impl IntoResponse, ErrorResponse> {
    let orders = sqlx::query_as!(
        OrderResponse,
        r#"
        SELECT id, user_id, symbol, price, quantity, filled_quantity, side, order_type, status, created_at, updated_at
        FROM orders
        WHERE user_id = $1 AND status IN ('PENDING', 'PARTIALLY_FILLED')
        ORDER BY created_at DESC
        "#,
        user_id
    )
    .fetch_all(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?;

    Ok(Json(orders))
}

/// Record order in database
async fn record_order(
    state: &AppState,
    entry: &OrderBookEntry,
    status: OrderStatus,
    filled_quantity: f64,
) -> Result<(), ErrorResponse> {
    sqlx::query!(
        r#"
        INSERT INTO orders (id, user_id, symbol, price, quantity, filled_quantity, side, order_type, status, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, 'LIMIT', $8, $9, $10)
        "#,
        entry.order_id,
        entry.user_id,
        entry.side.as_str(),
        entry.price,
        entry.quantity,
        filled_quantity,
        status.as_str(),
        entry.timestamp,
        entry.timestamp
    )
    .execute(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?;

    Ok(())
}

/// Record trade in database
async fn record_trade(state: &AppState, trade: &Trade) -> Result<(), ErrorResponse> {
    sqlx::query!(
        r#"
        INSERT INTO trades (id, symbol, price, quantity, buyer_id, seller_id, buy_order_id, sell_order_id, timestamp)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
        trade.id,
        trade.symbol,
        trade.price,
        trade.quantity,
        trade.buyer_id,
        trade.seller_id,
        trade.buy_order_id,
        trade.sell_order_id,
        trade.timestamp
    )
    .execute(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?;

    Ok(())
}

// Helper implementations
impl OrderStatus {
    fn as_str(&self) -> &'static str {
        match self {
            OrderStatus::Pending => "PENDING",
            OrderStatus::PartiallyFilled => "PARTIALLY_FILLED",
            OrderStatus::Filled => "FILLED",
            OrderStatus::Cancelled => "CANCELLED",
            OrderStatus::Rejected => "REJECTED",
        }
    }
}
