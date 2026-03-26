//! User model and authentication structures

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::Validate;

/// User registration request
#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct RegisterRequest {
    #[validate(email(message = "Invalid email format"))]
    pub email: String,
    
    #[validate(length(min = 8, message = "Password must be at least 8 characters"))]
    pub password: String,
    
    #[validate(length(min = 1, max = 50, message = "First name is required"))]
    pub first_name: String,
    
    #[validate(length(min = 1, max = 50, message = "Last name is required"))]
    pub last_name: String,
}

/// User login request
#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct LoginRequest {
    #[validate(email(message = "Invalid email format"))]
    pub email: String,
    
    #[validate(length(min = 1, message = "Password is required"))]
    pub password: String,
}

/// Authentication response with JWT token
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub user: UserResponse,
}

/// User response (safe for client consumption)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserResponse {
    pub id: Uuid,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub balance: f64,
    pub created_at: DateTime<Utc>,
}

/// JWT claims for authentication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,      // User ID
    pub email: String,
    pub exp: usize,     // Expiration time (timestamp)
    pub iat: usize,     // Issued at (timestamp)
}

impl Claims {
    /// Create new claims for a user
    pub fn new(user_id: Uuid, email: String, expiration_seconds: u64) -> Self {
        let now = Utc::now();
        Self {
            sub: user_id,
            email,
            exp: (now.timestamp() as usize) + expiration_seconds as usize,
            iat: now.timestamp() as usize,
        }
    }
}
