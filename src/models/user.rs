use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    error::AppError,
    validation::{check_length, finish, Validate},
};


impl Validate for CreateUser {
    fn validate(&self) -> Result<(), AppError> {
        let mut errors = Vec::new();

        check_length(&mut errors, "username", &self.username, 3, 30);
        if !self.username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            errors.push("username may only contain letters, numbers and underscores".to_string());
        }

        if !is_valid_email(&self.email) {
            errors.push("email is not valid".to_string());
        }

        let password_len = self.password.chars().count();
        if !(8..=128).contains(&password_len) {
            errors.push("password must be between 8 and 128 characters".to_string());
        }

        finish(errors)
    }
}

fn is_valid_email(email: &str) -> bool {
    let email = email.trim();
    if email.len() > 254 {
        return false;
    }

    match email.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        }
        None => false,
    }
}

#[derive(Deserialize)]
pub struct CreateUser {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Serialize, Deserialize)]
pub struct User {
    pub id: i32,
    pub username: String,
    pub email: String,
    pub created_at: DateTime<Utc>,
}

/// What everyone can see about a user. No email.
#[derive(Serialize)]
pub struct PublicUser {
    pub id: i32,
    pub username: String,
    pub created_at: DateTime<Utc>,
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_emails() {
        for email in ["bob@x.com", "a.b@mail.example.org", "  bob@x.com  "] {
            assert!(is_valid_email(email), "should accept {email:?}");
        }
    }
    
    #[test]
    fn rejects_invalid_emails() {
        for email in ["", "abc", "@x.com", "a@b", "a@.com", "a@b@c.com"] {
            assert!(!is_valid_email(email), "should reject {email:?}");
        }
    }
}