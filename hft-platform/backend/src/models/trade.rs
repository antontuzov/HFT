//! Trade history model

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Trade history response for clients
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeHistory {
    pub id: Uuid,
    pub symbol: String,
    pub price: f64,
    pub quantity: f64,
    pub side: String,  // "BUY" or "SELL" from user's perspective
    pub fee: f64,
    pub total: f64,
    pub timestamp: DateTime<Utc>,
}

/// Market trade (public trade data)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketTrade {
    pub id: Uuid,
    pub symbol: String,
    pub price: f64,
    pub quantity: f64,
    pub timestamp: DateTime<Utc>,
}
