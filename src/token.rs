use chrono::{Duration, Utc};
use jsonwebtoken::{encode, errors::Error, EncodingKey, Header};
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

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{decode, DecodingKey, Validation};

    const SECRET: &str = "a-secret-that-is-only-used-in-tests";

    fn read(token: &str, secret: &str) -> Result<Claims, Error> {
        let key = DecodingKey::from_secret(secret.as_bytes())?;
        let data = decode::<Claims>(token, &key, &Validation::default())?;
        Ok(data.claims)
    }

    #[test]
    fn token_contains_the_user_id() {
        let token = create_token(42, SECRET).unwrap();
        assert_eq!(read(&token, SECRET).unwrap().sub, "42");
    }

    #[test]
    fn token_is_rejected_with_another_secret() {
        let token = create_token(42, SECRET).unwrap();
        assert!(read(&token, "another-secret-that-is-long-enough!").is_err());
    }
}