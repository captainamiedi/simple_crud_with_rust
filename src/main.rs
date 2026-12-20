mod auth_user;
mod config;
mod error;
mod middleware;
mod models;
mod password;
mod routes;
mod state;
mod token;
mod validation;

#[cfg(test)]
mod tests;

use std::{net::SocketAddr, time::Duration};

use dotenvy::dotenv;
use sqlx::postgres::PgPoolOptions;
use tracing::{info, Level};

use crate::{config::Config, state::AppState};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_max_level(Level::INFO).init();

    if let Err(err) = run().await {
        tracing::error!("Startup failed: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();
    let config = Config::from_env()?;

    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .map_err(|e| format!("could not connect to the database: {e}"))?;
    info!("Connected to the database");

    sqlx::migrate!().run(&pool).await?;
    info!("Migrations applied");

    let state = AppState { pool, jwt_secret: config.jwt_secret };
    let app = routes::router().with_state(state);
    let app = middleware::add_middleware(app, config.cors_origin);

    let address = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|e| format!("could not listen on port {}: {e}", config.port))?;
    info!("Server is running on http://{address}");

    axum::serve(listener, app).await?;
    Ok(())
}