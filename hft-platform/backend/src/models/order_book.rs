//! Order Book model for ultra-low latency order matching
//! 
//! Uses DashMap for concurrent access without locks.
//! Maintains separate bid and ask price levels.

use chrono::{DateTime, Utc};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Price level in the order book
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceLevel {
    pub price: f64,
    pub quantity: f64,
    pub order_count: usize,
}

/// Order book entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBookEntry {
    pub order_id: Uuid,
    pub user_id: Uuid,
    pub price: f64,
    pub quantity: f64,
    pub filled_quantity: f64,
    pub side: OrderSide,
    pub timestamp: DateTime<Utc>,
}

/// Order side (Buy or Sell)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderSide {
    Buy,
    Sell,
}

impl OrderSide {
    pub fn as_str(&self) -> &'static str {
        match self {
            OrderSide::Buy => "BUY",
            OrderSide::Sell => "SELL",
        }
    }
}

/// Order type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderType {
    Market,
    Limit,
}

/// Order status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderStatus {
    Pending,
    PartiallyFilled,
    Filled,
    Cancelled,
    Rejected,
}

/// Order Book maintaining bids and asks
#[derive(Debug)]
pub struct OrderBook {
    /// Trading pair symbol (e.g., "BTC/USD")
    pub symbol: String,
    /// Bid orders (buy orders) - sorted by price descending
    pub bids: DashMap<f64, Vec<OrderBookEntry>>,
    /// Ask orders (sell orders) - sorted by price ascending
    pub asks: DashMap<f64, Vec<OrderBookEntry>>,
    /// Last traded price
    pub last_price: Option<f64>,
    /// 24h volume
    pub volume_24h: f64,
    /// Last update timestamp
    pub last_update: DateTime<Utc>,
}

impl OrderBook {
    /// Create a new order book for a trading pair
    pub fn new(symbol: &str) -> Self {
        Self {
            symbol: symbol.to_string(),
            bids: DashMap::new(),
            asks: DashMap::new(),
            last_price: None,
            volume_24h: 0.0,
            last_update: Utc::now(),
        }
    }

    /// Add an order to the book
    pub fn add_order(&self, entry: OrderBookEntry) {
        match entry.side {
            OrderSide::Buy => {
                self.bids
                    .entry(entry.price)
                    .or_insert_with(Vec::new)
                    .push(entry);
            }
            OrderSide::Sell => {
                self.asks
                    .entry(entry.price)
                    .or_insert_with(Vec::new)
                    .push(entry);
            }
        }
        self.last_update = Utc::now();
    }

    /// Remove an order from the book
    pub fn remove_order(&self, order_id: &Uuid) -> Option<OrderBookEntry> {
        // Search in bids
        for mut entry in self.bids.iter_mut() {
            if let Some(pos) = entry.value().iter().position(|o| o.order_id == *order_id) {
                return Some(entry.value_mut().remove(pos));
            }
        }
        
        // Search in asks
        for mut entry in self.asks.iter_mut() {
            if let Some(pos) = entry.value().iter().position(|o| o.order_id == *order_id) {
                return Some(entry.value_mut().remove(pos));
            }
        }
        
        None
    }

    /// Get top bid price
    pub fn get_best_bid(&self) -> Option<f64> {
        self.bids.iter().map(|e| *e.key()).max_by(|a, b| a.partial_cmp(b).unwrap())
    }

    /// Get top ask price
    pub fn get_best_ask(&self) -> Option<f64> {
        self.asks.iter().map(|e| *e.key()).min_by(|a, b| a.partial_cmp(b).unwrap())
    }

    /// Get order book snapshot for clients
    pub fn get_snapshot(&self, depth: usize) -> OrderBookSnapshot {
        let mut bids: Vec<PriceLevel> = self.bids
            .iter()
            .map(|e| {
                let orders = e.value();
                PriceLevel {
                    price: *e.key(),
                    quantity: orders.iter().map(|o| o.quantity - o.filled_quantity).sum(),
                    order_count: orders.len(),
                }
            })
            .collect();
        bids.sort_by(|a, b| b.price.partial_cmp(&a.price).unwrap());
        bids.truncate(depth);

        let mut asks: Vec<PriceLevel> = self.asks
            .iter()
            .map(|e| {
                let orders = e.value();
                PriceLevel {
                    price: *e.key(),
                    quantity: orders.iter().map(|o| o.quantity - o.filled_quantity).sum(),
                    order_count: orders.len(),
                }
            })
            .collect();
        asks.sort_by(|a, b| a.price.partial_cmp(&b.price).unwrap());
        asks.truncate(depth);

        OrderBookSnapshot {
            symbol: self.symbol.clone(),
            bids,
            asks,
            last_price: self.last_price,
            timestamp: Utc::now(),
        }
    }

    /// Match orders and return executed trades
    pub fn match_order(&self, new_order: &OrderBookEntry) -> Vec<Trade> {
        let mut trades = Vec::new();
        
        match new_order.side {
            OrderSide::Buy => {
                // Match against asks (sell orders)
                let mut remaining_qty = new_order.quantity;
                
                let mut ask_prices: Vec<f64> = self.asks.iter().map(|e| *e.key()).collect();
                ask_prices.sort_by(|a, b| a.partial_cmp(b).unwrap());
                
                for ask_price in ask_prices {
                    if remaining_qty <= 0.0 {
                        break;
                    }
                    
                    if let Some(mut ask_entries) = self.asks.get_mut(&ask_price) {
                        for ask_entry in ask_entries.iter_mut() {
                            if ask_entry.quantity - ask_entry.filled_quantity <= 0.0 {
                                continue;
                            }
                            
                            let fill_qty = (remaining_qty)
                                .min(ask_entry.quantity - ask_entry.filled_quantity);
                            
                            let trade = Trade {
                                id: Uuid::new_v4(),
                                symbol: self.symbol.clone(),
                                price: ask_price,
                                quantity: fill_qty,
                                buyer_id: new_order.user_id,
                                seller_id: ask_entry.user_id,
                                buy_order_id: new_order.order_id,
                                sell_order_id: ask_entry.order_id,
                                timestamp: Utc::now(),
                            };
                            
                            trades.push(trade);
                            
                            remaining_qty -= fill_qty;
                            self.last_price = Some(ask_price);
                            self.volume_24h += fill_qty;
                        }
                    }
                }
            }
            OrderSide::Sell => {
                // Match against bids (buy orders)
                let mut remaining_qty = new_order.quantity;
                
                let mut bid_prices: Vec<f64> = self.bids.iter().map(|e| *e.key()).collect();
                bid_prices.sort_by(|a, b| b.partial_cmp(a).unwrap());
                
                for bid_price in bid_prices {
                    if remaining_qty <= 0.0 {
                        break;
                    }
                    
                    if let Some(mut bid_entries) = self.bids.get_mut(&bid_price) {
                        for bid_entry in bid_entries.iter_mut() {
                            if bid_entry.quantity - bid_entry.filled_quantity <= 0.0 {
                                continue;
                            }
                            
                            let fill_qty = (remaining_qty)
                                .min(bid_entry.quantity - bid_entry.filled_quantity);
                            
                            let trade = Trade {
                                id: Uuid::new_v4(),
                                symbol: self.symbol.clone(),
                                price: bid_price,
                                quantity: fill_qty,
                                buyer_id: bid_entry.user_id,
                                seller_id: new_order.user_id,
                                buy_order_id: bid_entry.order_id,
                                sell_order_id: new_order.order_id,
                                timestamp: Utc::now(),
                            };
                            
                            trades.push(trade);
                            
                            remaining_qty -= fill_qty;
                            self.last_price = Some(bid_price);
                            self.volume_24h += fill_qty;
                        }
                    }
                }
            }
        }
        
        self.last_update = Utc::now();
        trades
    }
}

/// Snapshot of the order book for client consumption
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBookSnapshot {
    pub symbol: String,
    pub bids: Vec<PriceLevel>,
    pub asks: Vec<PriceLevel>,
    pub last_price: Option<f64>,
    pub timestamp: DateTime<Utc>,
}

/// Trade execution record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trade {
    pub id: Uuid,
    pub symbol: String,
    pub price: f64,
    pub quantity: f64,
    pub buyer_id: Uuid,
    pub seller_id: Uuid,
    pub buy_order_id: Uuid,
    pub sell_order_id: Uuid,
    pub timestamp: DateTime<Utc>,
}
