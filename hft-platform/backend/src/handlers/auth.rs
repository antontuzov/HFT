//! Authentication handlers (register, login)

use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use jsonwebtoken::{encode, EncodingKey, Header};
use uuid::Uuid;
use validator::Validate;

use crate::{
    handlers::ErrorResponse,
    models::user::{AuthResponse, Claims, LoginRequest, RegisterRequest, UserResponse},
    AppState,
};

/// Register a new user
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<impl IntoResponse, ErrorResponse> {
    // Validate input
    if let Err(e) = req.validate() {
        return Err(ErrorResponse::bad_request(e.to_string()));
    }

    // Hash password
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let password_hash = argon2
        .hash_password(req.password.as_bytes(), &salt)
        .map_err(|e| ErrorResponse::internal(format!("Failed to hash password: {}", e)))?
        .to_string();

    // Create user in database
    let user_id = Uuid::new_v4();
    
    sqlx::query!(
        r#"
        INSERT INTO users (id, email, password_hash, first_name, last_name, balance, created_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
        user_id,
        req.email,
        password_hash,
        req.first_name,
        req.last_name,
        10000.0, // Demo: Start with $10,000 balance
        chrono::Utc::now(),
    )
    .execute(state.db.pool())
    .await
    .map_err(|e| {
        if e.to_string().contains("duplicate key") {
            ErrorResponse::bad_request("Email already registered")
        } else {
            ErrorResponse::internal(format!("Database error: {}", e))
        }
    })?;

    // Generate JWT token
    let token = generate_token(user_id, req.email.clone(), &state.jwt_secret)?;

    let response = AuthResponse {
        token,
        token_type: "Bearer".to_string(),
        expires_in: 86400, // 24 hours
        user: UserResponse {
            id: user_id,
            email: req.email,
            first_name: req.first_name,
            last_name: req.last_name,
            balance: 10000.0,
            created_at: chrono::Utc::now(),
        },
    };

    Ok((StatusCode::CREATED, Json(response)))
}

/// Login user
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<impl IntoResponse, ErrorResponse> {
    // Validate input
    if let Err(e) = req.validate() {
        return Err(ErrorResponse::bad_request(e.to_string()));
    }

    // Find user by email
    let user = sqlx::query!(
        r#"
        SELECT id, email, password_hash, first_name, last_name, balance, created_at
        FROM users
        WHERE email = $1
        "#,
        req.email
    )
    .fetch_optional(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?
    .ok_or_else(|| ErrorResponse::unauthorized("Invalid email or password"))?;

    // Verify password
    let parsed_hash = PasswordHash::new(&user.password_hash)
        .map_err(|_| ErrorResponse::unauthorized("Invalid email or password"))?;

    Argon2::default()
        .verify_password(req.password.as_bytes(), &parsed_hash)
        .map_err(|_| ErrorResponse::unauthorized("Invalid email or password"))?;

    // Generate JWT token
    let token = generate_token(user.id, user.email.clone(), &state.jwt_secret)?;

    let response = AuthResponse {
        token,
        token_type: "Bearer".to_string(),
        expires_in: 86400,
        user: UserResponse {
            id: user.id,
            email: user.email,
            first_name: user.first_name,
            last_name: user.last_name,
            balance: user.balance,
            created_at: user.created_at,
        },
    };

    Ok(Json(response))
}

/// Get current user profile
pub async fn get_profile(
    State(state): State<AppState>,
    user_id: Uuid,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user = sqlx::query!(
        r#"
        SELECT id, email, first_name, last_name, balance, created_at
        FROM users
        WHERE id = $1
        "#,
        user_id
    )
    .fetch_optional(state.db.pool())
    .await
    .map_err(|e| ErrorResponse::internal(format!("Database error: {}", e)))?
    .ok_or_else(|| ErrorResponse::not_found("User not found"))?;

    let response = UserResponse {
        id: user.id,
        email: user.email,
        first_name: user.first_name,
        last_name: user.last_name,
        balance: user.balance,
        created_at: user.created_at,
    };

    Ok(Json(response))
}

/// Generate JWT token
fn generate_token(
    user_id: Uuid,
    email: String,
    secret: &str,
) -> Result<String, ErrorResponse> {
    let claims = Claims::new(user_id, email, 86400); // 24 hours

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| ErrorResponse::internal(format!("Failed to generate token: {}", e)))
}
