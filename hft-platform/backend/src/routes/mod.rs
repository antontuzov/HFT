//! Routes module

pub mod auth;
pub mod market;
pub mod order;

pub use auth::router as auth_router;
pub use market::router as market_router;
pub use order::router as order_router;
