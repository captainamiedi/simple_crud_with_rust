use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, errors::Error, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: i64,
}

impl From<Error> for AppError {
    fn from(err: Error) -> Self {
        AppError::Internal(err.to_string())
    }
}

pub fn create_token(user_id: i32, secret: &str) -> Result<String, AppError> {
    let claims = Claims {
        sub: user_id.to_string(),
        exp: (Utc::now() + Duration::hours(1)).timestamp(),
    };
    let key = EncodingKey::from_secret(secret.as_bytes())?;

    Ok(encode(&Header::default(), &claims, &key)?)
}

pub fn verify_token(token: &str, secret: &str) -> Result<i32, AppError> {
    let key = DecodingKey::from_secret(secret.as_bytes())?;
    let data = decode::<Claims>(token, &key, &Validation::default())
        .map_err(|_| AppError::InvalidToken)?;

    data.claims.sub.parse().map_err(|_| AppError::InvalidToken)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "a-secret-that-is-only-used-in-tests";

    #[test]
    fn token_contains_the_user_id() {
        let token = create_token(42, SECRET).unwrap();
        assert_eq!(verify_token(&token, SECRET).unwrap(), 42);
    }

    #[test]
    fn token_is_rejected_with_another_secret() {
        let token = create_token(42, SECRET).unwrap();
        let result = verify_token(&token, "another-secret-that-is-long-enough!");
        assert!(matches!(result, Err(AppError::InvalidToken)));
    }

    #[test]
    fn expired_token_is_rejected() {
        let claims = Claims {
            sub: "42".to_string(),
            exp: (Utc::now() - Duration::hours(1)).timestamp(),
        };
        let key = EncodingKey::from_secret(SECRET.as_bytes()).unwrap();
        let token = encode(&Header::default(), &claims, &key).unwrap();

        assert!(matches!(verify_token(&token, SECRET), Err(AppError::InvalidToken)));
    }
}