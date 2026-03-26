//! Order routes

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Router,
};
use uuid::Uuid;

use crate::{
    handlers::order::{
        cancel_order, get_open_orders, get_order, get_order_history, place_order,
    },
    middleware::auth::extract_user_id,
    AppState,
};

/// Create order router
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/place", post(place_order_handler))
        .route("/cancel/:order_id", post(cancel_order_handler))
        .route("/:order_id", get(get_order_handler))
        .route("/history", get(get_order_history_handler))
        .route("/open", get(get_open_orders_handler))
}

/// Wrapper handlers that extract user ID from request

async fn place_order_handler(
    state: State<AppState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> impl axum::response::IntoResponse {
    let user_id = request
        .extensions()
        .get::<Uuid>()
        .copied()
        .expect("User ID should be set by auth middleware");
    place_order(state, user_id, next).await
}

async fn cancel_order_handler(
    Path(order_id): Path<Uuid>,
    state: State<AppState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> impl axum::response::IntoResponse {
    let user_id = request
        .extensions()
        .get::<Uuid>()
        .copied()
        .expect("User ID should be set by auth middleware");
    cancel_order(state, user_id, Path(order_id)).await
}

async fn get_order_handler(
    Path(order_id): Path<Uuid>,
    state: State<AppState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> impl axum::response::IntoResponse {
    let user_id = request
        .extensions()
        .get::<Uuid>()
        .copied()
        .expect("User ID should be set by auth middleware");
    get_order(state, user_id, Path(order_id)).await
}

async fn get_order_history_handler(
    state: State<AppState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> impl axum::response::IntoResponse {
    let user_id = request
        .extensions()
        .get::<Uuid>()
        .copied()
        .expect("User ID should be set by auth middleware");
    get_order_history(state, user_id, next).await
}

async fn get_open_orders_handler(
    state: State<AppState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> impl axum::response::IntoResponse {
    let user_id = request
        .extensions()
        .get::<Uuid>()
        .copied()
        .expect("User ID should be set by auth middleware");
    get_open_orders(state, user_id).await
}
