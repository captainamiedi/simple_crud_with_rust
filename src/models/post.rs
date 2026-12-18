use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    error::AppError,
    validation::{check_length, finish, Validate},
};


impl Validate for CreatePost {
    fn validate(&self) -> Result<(), AppError> {
        let mut errors = Vec::new();

        check_length(&mut errors, "title", &self.title, 1, 200);
        check_length(&mut errors, "body", &self.body, 1, 10_000);

        finish(errors)
    }
}

impl Validate for UpdatePost {
    fn validate(&self) -> Result<(), AppError> {
        let mut errors = Vec::new();

        check_length(&mut errors, "title", &self.title, 1, 200);
        check_length(&mut errors, "body", &self.body, 1, 10_000);

        finish(errors)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Post {
    pub id: i32,
    pub user_id: Option<i32>,
    pub title: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize)]
pub struct CreatePost {
    pub title: String,
    pub body: String,
    pub user_id: Option<i32>,
}

#[derive(Serialize, Deserialize)]
pub struct UpdatePost {
    pub title: String,
    pub body: String,
    pub user_id: Option<i32>,
}