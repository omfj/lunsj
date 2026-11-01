//! HTTP route handlers.

use axum::Form;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use maud::Markup;

use crate::domain::LunchForm;
use crate::state::AppState;
use crate::view;

/// Error type that turns any internal error into a 500 response.
pub struct AppError(anyhow::Error);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        tracing::error!("{:#}", self.0);
        (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong").into_response()
    }
}

impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(err: E) -> Self {
        Self(err.into())
    }
}

pub async fn home(State(state): State<AppState>) -> Result<Markup, AppError> {
    let lunches = state.lunch_repo.all().await?;
    let dishes = state.dish_repo.today().await?;
    Ok(view::home(&lunches, &dishes))
}

pub async fn create_lunch(
    State(state): State<AppState>,
    Form(lunch): Form<LunchForm>,
) -> Result<Response, AppError> {
    if !lunch.is_valid() {
        return Ok((StatusCode::BAD_REQUEST, "Invalid lunch").into_response());
    }
    state.lunch_repo.create(&lunch).await?;
    Ok(Redirect::to("/").into_response())
}

pub async fn edit_lunch(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    match state.lunch_repo.by_id(id).await? {
        Some(lunch) => Ok(view::edit(&lunch).into_response()),
        None => Ok((StatusCode::NOT_FOUND, "Lunch not found").into_response()),
    }
}

pub async fn update_lunch(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Form(lunch): Form<LunchForm>,
) -> Result<Response, AppError> {
    if !lunch.is_valid() {
        return Ok((StatusCode::BAD_REQUEST, "Invalid lunch").into_response());
    }
    state.lunch_repo.update(id, lunch).await?;
    Ok(Redirect::to("/").into_response())
}

pub async fn delete_lunch(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Redirect, AppError> {
    state.lunch_repo.delete(id).await?;
    Ok(Redirect::to("/"))
}
