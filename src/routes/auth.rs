use axum::{extract::State, Json};

use crate::{
    error::AppError,
    models::{Login, LoginResponse},
    password::{hash_password, verify_password},
    state::AppState,
    token::create_token,
};

pub async fn login(
    State(state): State<AppState>,
    Json(login): Json<Login>,
) -> Result<Json<LoginResponse>, AppError> {
    let email = login.email.trim().to_lowercase();

    let user = sqlx::query!("SELECT id, password_hash FROM users WHERE email = $1", email)
        .fetch_optional(&state.pool)
        .await?;

    let Some(user) = user else {
        // Do the same slow work as for a real user, so timing gives nothing away.
        hash_password(login.password).await?;
        return Err(AppError::Unauthorized);
    };

    if !verify_password(login.password, user.password_hash).await? {
        return Err(AppError::Unauthorized);
    }

    let token = create_token(user.id, &state.jwt_secret)?;
    Ok(Json(LoginResponse { token }))
}