mod error;
mod state;
mod models;
mod routes;
mod password;
mod validation;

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
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = PgPoolOptions::new().connect(&url).await?;
    info!("Connected to the database!");

    sqlx::migrate!().run(&pool).await?;

    info!("Database migrations applied successfully!");

    let app = routes::router().with_state(AppState { pool });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:5000").await.unwrap();
    info!("Server is running on http://0.0.0.0:5000");
    axum::serve(listener, app).await.unwrap();

    Ok(())
}
