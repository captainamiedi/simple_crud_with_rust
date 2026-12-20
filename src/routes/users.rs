use axum::{
    extract::{Path, Query, State},
    Json,
};

use chrono::{ Utc};


use crate::{
    error::AppError,
    models::{Pagination, Post, User, CreateUser, PublicUser},
    state::AppState,
    password::hash_password,
    auth_user::AuthUser,
};

use crate::validation::Validate;

pub async fn get_users(
    State(state): State<AppState>,
    Query(pagination): Query<Pagination>
) -> Result<Json<Vec<PublicUser>>, AppError> {
    let limit = pagination.limit.clamp(1, 100);
    let offset = pagination.offset.max(0);


    let users = sqlx::query_as!(PublicUser, "SELECT id, username, created_at FROM users ORDER BY id LIMIT $1 OFFSET $2", limit, offset)
        .fetch_all(&state.pool)
        .await?;

    Ok(Json(users))
}

pub async fn get_user(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<PublicUser>, AppError> {
    let user = sqlx::query_as!(
        PublicUser,
        "SELECT id, username, created_at FROM users WHERE id = $1",
        id
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(Json(user))
}

pub async fn delete_user(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<serde_json::Value>, AppError> {
    if user.id != id {
        return Err(AppError::Forbidden);
    }
    let result = sqlx::query!("DELETE FROM users WHERE id = $1", id)
        .execute(&state.pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    Ok(Json(serde_json::json!({"message": "User deleted successfully"})))
}

pub async fn create_user(
    State(state): State<AppState>,
    Json(new_user): Json<CreateUser>,
) -> Result<Json<User>, AppError> {
    new_user.validate()?;
    let username = new_user.username.trim();
    let email = new_user.email.trim().to_lowercase();
    let password_hash = hash_password(new_user.password).await?;

    let user = sqlx::query_as!(
        User,
        "INSERT INTO users (username, email, password_hash, created_at) VALUES ($1, $2, $3, $4) RETURNING id, username, email, created_at",
        username,
        email,
        password_hash,
        Utc::now()
    )
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(user))
}

pub async fn get_user_posts(
    State(state): State<AppState>,
    Path(user_id): Path<i32>,
) -> Result<Json<Vec<Post>>, AppError> {
    let user_exists = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM users WHERE id = $1
        ) AS "exists!"
        "#,
        user_id
    )
    .fetch_one(&state.pool)
    .await?;

    if !user_exists {
        return Err(AppError::NotFound);
    }

    let posts = sqlx::query_as!(
        Post,
        "SELECT id, user_id, title, body, created_at FROM posts WHERE user_id = $1 ORDER BY id",
        user_id
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(posts))
}

pub async fn get_me(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<User>, AppError> {
    let me = sqlx::query_as!(
        User,
        "SELECT id, username, email, created_at FROM users WHERE id = $1",
        user.id
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(Json(me))
}