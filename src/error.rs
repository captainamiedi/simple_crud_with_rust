use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};

#[derive(Debug)]
pub enum AppError {
    NotFound,
    Conflict(String),
    BadRequest(String),
    Validation(Vec<String>),
    Internal(String),
    Unauthorized,
    InvalidToken,
    Forbidden,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "Resource not found".to_string()),
            AppError::Conflict(msg) => (StatusCode::CONFLICT, msg),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::Internal(err) => {
                tracing::error!("Internal server error: {err}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error".to_string())
            }
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "Invalid email or password".to_string()),
            AppError::InvalidToken => (StatusCode::UNAUTHORIZED, "Missing or invalid token".to_string()),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "You are not allowed to do this".to_string()),
            AppError::Validation(errors) => {
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(serde_json::json!({ "error": "validation failed", "details": errors })),
                )
                .into_response();
            }
        };
        
        (status, Json(serde_json::json!({ "error": message }))).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::RowNotFound => AppError::NotFound,
            sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                let message = match db_err.constraint() {
                    Some("users_username_key") => "Username already exists".to_string(),
                    Some("users_email_key") => "Email already exists".to_string(),
                    _ => "a record with that value already exists".to_string(),
                };
                AppError::Conflict(message.to_string())
            }
            sqlx::Error::Database(db_err) if db_err.is_foreign_key_violation() => {
                let message = match db_err.constraint() {
                    Some("posts_user_id_fkey") => "User ID does not exist".to_string(),
                    _ => "reference record does not exist".to_string(),
                };
                AppError::BadRequest(message.to_string())
            }
            other => AppError::Internal(other.to_string()),
        }
    }
}