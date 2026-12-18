use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::{routes, state::AppState};

fn app(pool: PgPool) -> Router {
    routes::router().with_state(AppState { pool })
}

async fn send(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let body = match body {
        Some(json) => Body::from(json.to_string()),
        None => Body::empty(),
    };
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("Content-Type", "application/json")
        .body(body)
        .unwrap();

    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);

    (status, json)
}


#[sqlx::test]
async fn missing_post_returns_404(pool: PgPool) {
    let app = app(pool);

    let (status, body) = send(&app, "GET", "/posts/1", None).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, json!({ "error": "Resource not found" }));
}

#[sqlx::test]
async fn creates_and_fetches_a_post(pool: PgPool) {
    let app = app(pool);

    let new_post = json!({ "title": "Hello", "body": "World", "user_id": null });
    let (status, created) = send(&app, "POST", "/posts", Some(new_post)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(created["title"], "Hello");

    let uri = format!("/posts/{}", created["id"]);
    let (status, fetched) = send(&app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[sqlx::test]
async fn empty_post_returns_every_validation_error(pool: PgPool) {
    let app = app(pool);

    let new_post = json!({ "title": "", "body": "", "user_id": null });
    let (status, body) = send(&app, "POST", "/posts", Some(new_post)).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body,
        json!({
            "error": "validation failed",
            "details": ["title must not be empty", "body must not be empty"],
        })
    );
}

#[sqlx::test]
async fn duplicate_email_ignores_case(pool: PgPool) {
    let app = app(pool);

    let first = json!({ "username": "bob", "email": "bob@x.com" });
    let (status, _) = send(&app, "POST", "/users", Some(first)).await;
    assert_eq!(status, StatusCode::OK);

    let second = json!({ "username": "bob2", "email": "Bob@X.com" });
    let (status, body) = send(&app, "POST", "/users", Some(second)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body, json!({ "error": "Email already exists" }));
}

#[sqlx::test]
async fn limit_is_capped_at_100(pool: PgPool) {
    sqlx::query("INSERT INTO posts (title, body) SELECT 'post ' || n, 'body' FROM generate_series(1, 150) AS n")
        .execute(&pool)
        .await
        .unwrap();
    let app = app(pool);

    let (status, body) = send(&app, "GET", "/posts?limit=99999", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 100);
}

#[sqlx::test]
async fn create_a_post_with_nonexistent_user_id_returns_400(pool: PgPool) {
    let app = app(pool);

    let new_post = json!({ "title": "Hello", "body": "World", "user_id": 9999 });
    let (status, body) = send(&app, "POST", "/posts", Some(new_post)).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, json!({ "error": "User ID does not exist" }));
}

#[sqlx::test]
async fn deleting_the_same_post_twice_returns_200_then_404(pool: PgPool) {
    let app = app(pool);

    let new_post = json!({ "title": "Hello", "body": "World", "user_id": null });
    let (status, created) = send(&app, "POST", "/posts", Some(new_post)).await;
    assert_eq!(status, StatusCode::OK);

    let uri = format!("/posts/{}", created["id"]);
    let (status, _) = send(&app, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = send(&app, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, json!({ "error": "Resource not found" }));
}

#[sqlx::test]
async fn deleting_a_user_also_deletes_their_posts(pool: PgPool) {
    let app = app(pool);

    let new_user = json!({ "username": "bob", "email": "bob@x.com" });
    let (status, created_user) = send(&app, "POST", "/users", Some(new_user)).await;
    assert_eq!(status, StatusCode::OK);

    let new_post = json!({ "title": "Hello", "body": "World", "user_id": created_user["id"] });
    let (status, created_post) = send(&app, "POST", "/posts", Some(new_post)).await;
    assert_eq!(status, StatusCode::OK);

    let user_uri = format!("/users/{}", created_user["id"]);
    let (status, _) = send(&app, "DELETE", &user_uri, None).await;
    assert_eq!(status, StatusCode::OK);

    let post_uri = format!("/posts/{}", created_post["id"]);
    let (status, body) = send(&app, "GET", &post_uri, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, json!({ "error": "Resource not found" }));
}

#[sqlx::test]
async fn posts_of_missing_user_returns_404(pool: PgPool) {
    let app = app(pool);

    let (status, body) = send(&app, "GET", "/users/9999/posts", None).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, json!({ "error": "Resource not found" }));
}