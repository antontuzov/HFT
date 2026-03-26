//! Authentication middleware for JWT validation

use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{decode, DecodingKey, Validation};
use uuid::Uuid;

use crate::{handlers::ErrorResponse, models::user::Claims, AppState};

/// JWT Authentication middleware
pub async fn middleware<B>(
    State(state): State<AppState>,
    mut request: Request<B>,
    next: Next<B>,
) -> Result<Response, ErrorResponse> {
    // Skip auth for certain paths
    let path = request.uri().path();
    if path == "/api/health" 
        || path == "/api/auth/register" 
        || path == "/api/auth/login"
        || path == "/ws"
    {
        return Ok(next.run(request).await);
    }

    // Extract token from Authorization header
    let auth_header = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| ErrorResponse::unauthorized("Missing Authorization header"))?;

    // Check for Bearer prefix
    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or_else(|| ErrorResponse::unauthorized("Invalid Authorization header format"))?;

    // Validate and decode JWT
    let mut validation = Validation::default();
    validation.validate_exp = true;

    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(state.jwt_secret.as_bytes()),
        &validation,
    )
    .map_err(|e| {
        ErrorResponse::unauthorized(format!("Invalid token: {}", e))
    })?;

    // Add user ID to request extensions
    request.extensions_mut().insert(token_data.claims.sub);

    Ok(next.run(request).await)
}

/// Extract user ID from request extensions
pub async fn extract_user_id(
    State(_): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, ErrorResponse> {
    let user_id = request
        .extensions()
        .get::<Uuid>()
        .copied()
        .ok_or_else(|| ErrorResponse::unauthorized("User ID not found in request"))?;

    // Store user_id in request extensions for handlers
    let (mut parts, body) = request.into_parts();
    parts.extensions.insert(user_id);
    
    let request = Request::from_parts(parts, body);
    Ok(next.run(request).await)
}
