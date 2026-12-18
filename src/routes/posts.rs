use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{ Utc};

use crate::{
    error::AppError,
    models::{CreatePost, Pagination, Post, UpdatePost},
    state::AppState,
};

use crate::validation::Validate;

pub async fn get_posts(
    State(state): State<AppState>,
    Query(pagination): Query<Pagination>
) -> Result<Json<Vec<Post>>, AppError> {
    let limit = pagination.limit.clamp(1, 100); 
    let offset = pagination.offset.max(0);


    let posts = sqlx::query_as!(Post, "SELECT id, user_id, title, body, created_at FROM posts ORDER BY id LIMIT $1 OFFSET $2", limit, offset)
        .fetch_all(&state.pool)
        .await?;

    Ok(Json(posts))
}

pub async fn create_post(
    State(state): State<AppState>,
    Json(new_post): Json<CreatePost>,
) -> Result<Json<Post>, AppError> {
    new_post.validate()?;
    let post = sqlx::query_as!(
        Post,
        "INSERT INTO posts (user_id, title, body, created_at) VALUES ($1, $2, $3, $4) RETURNING id, title, body, user_id, created_at",
        new_post.user_id,
        new_post.title,
        new_post.body,
        Utc::now()
    )
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(post))
}

pub async fn update_post(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(updated_post): Json<UpdatePost>,
) -> Result<Json<Post>, AppError> {
    updated_post.validate()?;
    let post = sqlx::query_as!(
        Post,
        "UPDATE posts SET title = $1, body = $2, user_id = $3 WHERE id = $4 RETURNING id, user_id, title, body, created_at",
        updated_post.title,
        updated_post.body,
        updated_post.user_id,
        id
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(Json(post))
}

pub async fn delete_post(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = sqlx::query!("DELETE FROM posts WHERE id = $1", id)
        .execute(&state.pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }    

    Ok(Json(serde_json::json!({"message": "Post deleted successfully"})))
}

pub async fn get_post(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<Post>, AppError> {
    let post = sqlx::query_as!(
        Post,
        "SELECT id, user_id, title, body, created_at FROM posts WHERE id = $1",
        id
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(Json(post))
}