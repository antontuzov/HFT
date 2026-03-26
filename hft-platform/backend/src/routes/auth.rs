//! Authentication routes

use axum::{
    extract::State,
    routing::{get, post},
    Router,
};
use uuid::Uuid;

use crate::{
    handlers::auth::{get_profile, login, register},
    middleware::auth::extract_user_id,
    AppState,
};

/// Create authentication router
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/me", get(get_profile_handler))
}

/// Wrapper handler that extracts user ID
async fn get_profile_handler(
    state: State<AppState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> impl axum::response::IntoResponse {
    // Extract user ID from request extensions (set by auth middleware)
    let user_id = request
        .extensions()
        .get::<Uuid>()
        .copied()
        .expect("User ID should be set by auth middleware");

    get_profile(state, user_id).await
}
