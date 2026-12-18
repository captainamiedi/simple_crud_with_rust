use axum::{
    extract::{Path, State, Query},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use dotenvy::dotenv;
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tracing::{info, Level};
use chrono::{DateTime, Utc};

#[derive(Debug)]
enum AppError {
    NotFound,
    Conflict(String),
    BadRequest(String),
    Internal(sqlx::Error),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "Resource not found".to_string()),
            AppError::Conflict(msg) => (StatusCode::CONFLICT, msg),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::Internal(err) => {
                tracing::error!("Internal server error: {:?}", err);
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error".to_string())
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
            other => AppError::Internal(other),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Post {
    id: i32,
    user_id: Option<i32>,
    title: String,
    body: String,
    created_at: DateTime<Utc>,
}

#[derive(Clone)]
struct AppState {
    pool: PgPool,
}

async fn get_posts(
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

async fn get_post(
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

#[derive(Serialize, Deserialize)]
struct CreatePost {
    title: String,
    body: String,
    user_id: Option<i32>,
}

async fn create_post(
    State(state): State<AppState>,
    Json(new_post): Json<CreatePost>,
) -> Result<Json<Post>, AppError> {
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

#[derive(Serialize, Deserialize)]
struct UpdatePost {
    title: String,
    body: String,
    user_id: Option<i32>,
}

async fn update_post(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(updated_post): Json<UpdatePost>,
) -> Result<Json<Post>, AppError> {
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

async fn delete_post(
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


async fn get_users(
    State(state): State<AppState>,
    Query(pagination): Query<Pagination>
) -> Result<Json<Vec<User>>, AppError> {
    let limit = pagination.limit.clamp(1, 100);
    let offset = pagination.offset.max(0);


    let users = sqlx::query_as!(User, "SELECT id, username, email, created_at FROM users ORDER BY id LIMIT $1 OFFSET $2", limit, offset)
        .fetch_all(&state.pool)
        .await?;

    Ok(Json(users))
}

async fn get_user(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<User>, AppError> {
    let user = sqlx::query_as!(
        User,
        "SELECT id, username, email, created_at FROM users WHERE id = $1",
        id
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(Json(user))
}

async fn delete_user(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = sqlx::query!("DELETE FROM users WHERE id = $1", id)
        .execute(&state.pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    Ok(Json(serde_json::json!({"message": "User deleted successfully"})))
}

#[derive(Serialize, Deserialize)]
struct CreateUser {
    username: String,
    email: String,
}

#[derive(Serialize, Deserialize)]
struct User {
    id: i32,
    username: String,
    email: String,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Pagination {
    #[serde(default = "default_limit")]
    limit: i64,
    #[serde(default)]
    offset: i64,
}

fn default_limit() -> i64 {
    20
}

async fn create_user(
    State(state): State<AppState>,
    Json(new_user): Json<CreateUser>,
) -> Result<Json<User>, AppError> {
    let user = sqlx::query_as!(
        User,
        "INSERT INTO users (username, email, created_at) VALUES ($1, $2, $3) RETURNING id, username, email, created_at",
        new_user.username,
        new_user.email,
        Utc::now()
    )
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(user))
}

async fn get_user_posts(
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

#[tokio::main]
async fn main() -> Result<(), sqlx::Error> {
    tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .init();

    dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = PgPoolOptions::new().connect(&url).await?;
    info!("Connected to the database!");

    sqlx::migrate!().run(&pool).await?;

    info!("Database migrations applied successfully!");

    let app = Router::new()
        .route("/", get(root))
        .route("/posts", get(get_posts).post(create_post))
        .route("/posts/{id}", get(get_post).put(update_post).delete(delete_post))
        .route("/users", post(create_user).get(get_users))
        .route("/users/{id}", get(get_user).delete(delete_user))
        .route("/users/{id}/posts", get(get_user_posts))
        .with_state(AppState { pool });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:5000").await.unwrap();
    info!("Server is running on http://0.0.0.0:5000");
    axum::serve(listener, app).await.unwrap();

    Ok(())
}

async fn root() -> &'static str {
    "Hello, world!"
}
