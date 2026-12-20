mod posts;
mod users;
mod auth;

use axum::{routing::{get, post}, Router};
    
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(root))
        .route("/login", post(auth::login))
        .route("/me", get(users::get_me))
        .route("/posts", get(posts::get_posts).post(posts::create_post))
        .route(
            "/posts/{id}",
            get(posts::get_post).put(posts::update_post).delete(posts::delete_post),
        )
        .route("/users", get(users::get_users).post(users::create_user))
        .route("/users/{id}", get(users::get_user).delete(users::delete_user))
        .route("/users/{id}/posts", get(users::get_user_posts))
}

async fn root() -> &'static str {
    "Hello, world!"
}