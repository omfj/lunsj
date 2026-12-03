//! HTTP route handlers.

use axum::Form;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use jiff::{SignedDuration, Timestamp};
use maud::Markup;

use crate::domain::LunchForm;
use crate::state::AppState;
use crate::{izy, view};

/// How long to wait between manual refreshes of the menu.
const REFRESH_COOLDOWN: SignedDuration = SignedDuration::from_mins(15);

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
    let week = state.dish_repo.week().await?;
    let sync = match state.izy_client {
        Some(_) => Some(view::SyncStatus {
            can_refresh: can_refresh(&state).await?,
            last_sync: state.kv_repo.last_sync().await?,
        }),
        None => None,
    };
    Ok(view::home(&lunches, &dishes, &week, sync.as_ref()))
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

/// Syncs the menu from Izy right away, at most once every [`REFRESH_COOLDOWN`].
pub async fn refresh_dishes(State(state): State<AppState>) -> Result<Redirect, AppError> {
    let Some(izy_client) = &state.izy_client else {
        return Ok(Redirect::to("/#meny"));
    };
    if !can_refresh(&state).await? {
        return Ok(Redirect::to("/#meny"));
    }

    state.kv_repo.set_last_manual_refresh_now().await?;
    if let Err(err) = izy::sync(&state, izy_client).await {
        tracing::warn!("unable to refresh menu from Izy: {err:#}");
    }
    Ok(Redirect::to("/#meny"))
}

/// Whether enough time has passed since the last manual refresh to allow another one.
async fn can_refresh(state: &AppState) -> Result<bool, AppError> {
    let last = state.kv_repo.last_manual_refresh().await?;
    Ok(last.is_none_or(|last| Timestamp::now().duration_since(last) >= REFRESH_COOLDOWN))
}
