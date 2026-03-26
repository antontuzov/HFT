//! Order model for trade execution

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::Validate;

use super::order_book::{OrderSide, OrderType};

/// Order placement request
#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct PlaceOrderRequest {
    #[validate(length(min = 1, message = "Symbol is required"))]
    pub symbol: String,
    
    #[validate(range(min = 0.0, message = "Price must be positive"))]
    pub price: f64,
    
    #[validate(range(min = 0.0, message = "Quantity must be positive"))]
    pub quantity: f64,
    
    pub side: OrderSide,
    pub order_type: OrderType,
}

/// Order response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub symbol: String,
    pub price: f64,
    pub quantity: f64,
    pub filled_quantity: f64,
    pub side: String,
    pub order_type: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Cancel order request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelOrderRequest {
    pub order_id: Uuid,
}

/// Order history filter
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrderHistoryFilter {
    pub symbol: Option<String>,
    pub status: Option<String>,
    pub side: Option<String>,
    pub limit: Option<u32>,
}
