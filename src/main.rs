mod error;
mod state;
mod models;
mod routes;
mod password;
mod validation;
mod token;
mod auth_user;
mod middleware;

#[cfg(test)]
mod tests;

use dotenvy::dotenv;
use sqlx::{postgres::PgPoolOptions};
use tracing::{info, Level};
use crate::state::AppState;

#[tokio::main]
async fn main() -> Result<(), sqlx::Error> {
    tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .init();

    dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");let jwt_secret = std::env::var("JWT_SECRET").expect("JWT_SECRET must be set");
    assert!(jwt_secret.len() >= 32, "JWT_SECRET must be at least 32 characters");
    let cors_origin = std::env::var("CORS_ORIGIN")
        .expect("CORS_ORIGIN must be set")
        .parse()
        .expect("CORS_ORIGIN must be a valid origin, like http://localhost:3000");

    let pool = PgPoolOptions::new().connect(&url).await?;
    info!("Connected to the database!");

    sqlx::migrate!().run(&pool).await?;

    info!("Database migrations applied successfully!");

    let app = routes::router().with_state(AppState { pool, jwt_secret });
    let app = middleware::add_middleware(app, cors_origin);
    
    let listener = tokio::net::TcpListener::bind("0.0.0.0:5000").await.unwrap();
    info!("Server is running on http://0.0.0.0:5000");
    axum::serve(listener, app).await.unwrap();

    Ok(())
}
