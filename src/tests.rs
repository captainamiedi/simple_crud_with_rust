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
    routes::router().with_state(AppState {
        pool,
        jwt_secret: "a-secret-that-is-only-used-in-tests".to_string(),
    })
}

fn user_json(username: &str, email: &str) -> Value {
    json!({ "username": username, "email": email, "password": "correct horse" })
}

async fn send(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    send_as(app, "", method, uri, body).await
}

async fn send_as(
    app: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let body = match body {
        Some(json) => Body::from(json.to_string()),
        None => Body::empty(),
    };
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {token}"))
        .body(body)
        .unwrap();

    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);

    (status, json)
}

/// Creates a user, logs in, and returns the user's id and token.
async fn sign_up(app: &Router, name: &str) -> (Value, String) {
    let email = format!("{name}@x.com");
    let (_, user) = send(app, "POST", "/users", Some(user_json(name, &email))).await;

    let login = json!({ "email": email, "password": "correct horse" });
    let (_, body) = send(app, "POST", "/login", Some(login)).await;

    (user["id"].clone(), body["token"].as_str().unwrap().to_string())
}

fn post_json() -> Value {
    json!({ "title": "Hello", "body": "World" })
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
    let (bob_id, bob) = sign_up(&app, "bob").await;

    let (status, created) = send_as(&app, &bob, "POST", "/posts", Some(post_json())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(created["title"], "Hello");
    assert_eq!(created["user_id"], bob_id);

    let uri = format!("/posts/{}", created["id"]);
    let (status, fetched) = send(&app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[sqlx::test]
async fn deleted_user_cannot_create_posts(pool: PgPool) {
    let app = app(pool);
    let (bob_id, bob) = sign_up(&app, "bob").await;
    send_as(&app, &bob, "DELETE", &format!("/users/{bob_id}"), None).await;

    let (status, body) = send_as(&app, &bob, "POST", "/posts", Some(post_json())).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, json!({ "error": "User ID does not exist" }));
}

#[sqlx::test]
async fn empty_post_returns_every_validation_error(pool: PgPool) {
    let app = app(pool);
    let (_, bob) = sign_up(&app, "bob").await;

    let new_post = json!({ "title": "", "body": "", "user_id": null });
    let (status, body) = send_as(&app, &bob, "POST", "/posts", Some(new_post)).await;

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

    let first = user_json("bob", "bob@x.com"); 
    let (status, _) = send(&app, "POST", "/users", Some(first)).await;
    assert_eq!(status, StatusCode::OK);

    let second = user_json("bob2", "Bob@X.com");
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
async fn deleting_the_same_post_twice_returns_200_then_404(pool: PgPool) {
    let app = app(pool);
    let (bob_id, bob) = sign_up(&app, "bob").await;

    let new_post = json!({ "title": "Hello", "body": "World", "user_id": bob_id });
    let (status, created) = send_as(&app, &bob, "POST", "/posts", Some(new_post)).await;
    assert_eq!(status, StatusCode::OK);

    let uri = format!("/posts/{}", created["id"]);
    let (status, _) = send_as(&app, &bob, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = send_as(&app, &bob, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, json!({ "error": "Resource not found" }));
}

#[sqlx::test]
async fn deleting_a_user_also_deletes_their_posts(pool: PgPool) {
    let app = app(pool);
    let (bob_id, bob) = sign_up(&app, "bob").await;

    let (status, created_post) = send_as(&app, &bob, "POST", "/posts", Some(post_json())).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send_as(&app, &bob, "DELETE", &format!("/users/{bob_id}"), None).await;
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

#[sqlx::test]
async fn password_is_hashed_and_never_returned(pool: PgPool) {
    let app = app(pool.clone());

    let (status, created) = send(&app, "POST", "/users", Some(user_json("bob", "bob@x.com"))).await;
    assert_eq!(status, StatusCode::OK);
    assert!(created.get("password").is_none());
    assert!(created.get("password_hash").is_none());

    let stored: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE username = 'bob'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(stored.starts_with("$argon2id$"));
}

#[sqlx::test]
async fn short_password_is_rejected(pool: PgPool) {
    let app = app(pool);

    let new_user = json!({ "username": "bob", "email": "bob@x.com", "password": "short" });
    let (status, body) = send(&app, "POST", "/users", Some(new_user)).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["details"], json!(["password must be between 8 and 128 characters"]));
}

#[sqlx::test]
async fn user_with_no_posts_returns_empty_array(pool: PgPool) {
    let app = app(pool);

    let (status, user) = send(&app, "POST", "/users", Some(user_json("bob", "bob@x.com"))).await;
    assert_eq!(status, StatusCode::OK);

    let uri = format!("/users/{}/posts", user["id"]);
    let (status, body) = send(&app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([]));
}

#[sqlx::test]
async fn login_returns_a_token(pool: PgPool) {
    let app = app(pool);
    send(&app, "POST", "/users", Some(user_json("bob", "bob@x.com"))).await;

    let login = json!({ "email": " Bob@X.com ", "password": "correct horse" });
    let (status, body) = send(&app, "POST", "/login", Some(login)).await;

    assert_eq!(status, StatusCode::OK);
    assert!(body["token"].is_string());
}

#[sqlx::test]
async fn wrong_password_and_unknown_email_look_the_same(pool: PgPool) {
    let app = app(pool);
    send(&app, "POST", "/users", Some(user_json("bob", "bob@x.com"))).await;

    let wrong_password = json!({ "email": "bob@x.com", "password": "wrong horse" });
    let unknown_email = json!({ "email": "amy@x.com", "password": "correct horse" });

    for login in [wrong_password, unknown_email] {
        let (status, body) = send(&app, "POST", "/login", Some(login)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body, json!({ "error": "Invalid email or password" }));
    }
}


#[sqlx::test]
async fn writing_without_a_token_returns_401(pool: PgPool) {
    let app = app(pool);

    for (method, uri, body) in [
        ("POST", "/posts", Some(post_json())),
        ("PUT", "/posts/1", Some(post_json())),
        ("DELETE", "/posts/1", None),
        ("DELETE", "/users/1", None),
    ] {
        let (status, body) = send(&app, method, uri, body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(body, json!({ "error": "Missing or invalid token" }));
    }
}

#[sqlx::test]
async fn only_the_author_can_change_a_post(pool: PgPool) {
    let app = app(pool);
    let (_, bob) = sign_up(&app, "bob").await;
    let (_, amy) = sign_up(&app, "amy").await;
    let (_, created) = send_as(&app, &bob, "POST", "/posts", Some(post_json())).await;
    let uri = format!("/posts/{}", created["id"]);
    let edit = json!({ "title": "Edited", "body": "World" });

    let (status, _) = send_as(&app, &amy, "PUT", &uri, Some(edit.clone())).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send_as(&app, &amy, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (_, unchanged) = send(&app, "GET", &uri, None).await;
    assert_eq!(unchanged, created);

    let (status, updated) = send_as(&app, &bob, "PUT", &uri, Some(edit)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "Edited");
}

#[sqlx::test]
async fn users_can_only_delete_themselves(pool: PgPool) {
    let app = app(pool);
    let (bob_id, bob) = sign_up(&app, "bob").await;
    let (_, amy) = sign_up(&app, "amy").await;
    let uri = format!("/users/{bob_id}");

    let (status, _) = send_as(&app, &amy, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send_as(&app, &bob, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn emails_are_not_public(pool: PgPool) {
    let app = app(pool);
    let (bob_id, _) = sign_up(&app, "bob").await;

    let (_, list) = send(&app, "GET", "/users", None).await;
    let (_, one) = send(&app, "GET", &format!("/users/{bob_id}"), None).await;

    assert_eq!(list[0]["username"], "bob");
    assert!(list[0].get("email").is_none());
    assert_eq!(one["username"], "bob");
    assert!(one.get("email").is_none());
}

#[sqlx::test]
async fn me_returns_your_own_email(pool: PgPool) {
    let app = app(pool);
    let (bob_id, bob) = sign_up(&app, "bob").await;

    let (status, me) = send_as(&app, &bob, "GET", "/me", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["id"], bob_id);
    assert_eq!(me["email"], "bob@x.com");
}

#[sqlx::test]
async fn me_without_a_token_returns_401(pool: PgPool) {
    let app = app(pool);

    let (status, _) = send(&app, "GET", "/me", None).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn cors_only_names_the_configured_origin(pool: PgPool) {
    let app = crate::middleware::add_middleware(
        app(pool),
        "http://localhost:3000".parse().unwrap(),
    );

    for origin in ["http://localhost:3000", "http://evil.example"] {
        let request = Request::builder()
            .method("OPTIONS")
            .uri("/posts")
            .header("Origin", origin)
            .header("Access-Control-Request-Method", "POST")
            .body(Body::empty())
            .unwrap();

        let response = app.clone().oneshot(request).await.unwrap();
        let allowed = response.headers().get("access-control-allow-origin");

        assert_eq!(allowed.unwrap(), "http://localhost:3000", "request from {origin}");
    }
}