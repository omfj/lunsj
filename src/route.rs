//! HTTP route handlers.

use std::fmt::Display;
use std::str::FromStr;

use axum::Form;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use maud::Markup;
use serde::{Deserialize, Deserializer};

use crate::state::AppState;
use crate::view;

/// A single row in the `lunch` table.
#[derive(Debug)]
pub struct Lunch {
    pub id: i64,
    pub name: String,
    pub ole_magnus: Option<i64>,
    pub mathias: Option<i64>,
    pub sander: Option<i64>,
    pub place: Option<Place>,
    pub date: String,
}

impl Lunch {
    /// The mean of the ratings that were given, or `None` if nobody rated it.
    #[expect(
        clippy::cast_precision_loss,
        reason = "ratings are 1-100, so the sum is exactly representable"
    )]
    pub fn average(&self) -> Option<f64> {
        let ratings: Vec<i64> = [self.ole_magnus, self.mathias, self.sander]
            .into_iter()
            .flatten()
            .collect();
        if ratings.is_empty() {
            return None;
        }
        Some(ratings.iter().sum::<i64>() as f64 / ratings.len() as f64)
    }
}

/// Places where you can eat lunch
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
pub enum Place {
    HMV13,
    HMV59,
}

impl Place {
    pub const ALL: [Self; 2] = [Self::HMV13, Self::HMV59];

    /// The name used both in the database and in form values.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HMV13 => "HMV 1-3",
            Self::HMV59 => "HMV 5-9",
        }
    }
}

impl FromStr for Place {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|place| place.as_str() == s)
            .ok_or_else(|| format!("unknown place: {s}"))
    }
}

/// Form data for registering a new lunch.
#[derive(Debug, Deserialize)]
pub struct NewLunch {
    pub name: String,
    #[serde(deserialize_with = "empty_as_none")]
    pub ole_magnus: Option<i64>,
    #[serde(deserialize_with = "empty_as_none")]
    pub mathias: Option<i64>,
    #[serde(deserialize_with = "empty_as_none")]
    pub sander: Option<i64>,
    #[serde(deserialize_with = "empty_as_none")]
    pub place: Option<Place>,
}

/// Treats an empty form field as `None`, since browsers submit blank inputs as `""`.
fn empty_as_none<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr<Err: Display>,
{
    let value = String::deserialize(deserializer)?;
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    value.parse().map(Some).map_err(serde::de::Error::custom)
}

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
    let lunches = sqlx::query_as!(
        Lunch,
        r#"SELECT
               id AS "id!",
               name AS "name!",
               ole_magnus,
               mathias,
               sander,
               place AS "place: Place",
               date AS "date!"
           FROM lunch
           WHERE NOT is_deleted
           ORDER BY date DESC, id DESC"#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(view::home(&lunches))
}

pub async fn create_lunch(
    State(state): State<AppState>,
    Form(lunch): Form<NewLunch>,
) -> Result<Response, AppError> {
    let ratings: Vec<i64> = [lunch.ole_magnus, lunch.mathias, lunch.sander]
        .into_iter()
        .flatten()
        .collect();
    if lunch.name.trim().is_empty()
        || ratings.is_empty()
        || ratings.iter().any(|r| !(1..=100).contains(r))
    {
        return Ok((StatusCode::BAD_REQUEST, "Invalid lunch").into_response());
    }

    let name = lunch.name.trim();
    sqlx::query!(
        "INSERT INTO lunch (name, ole_magnus, mathias, sander, place, date)
         VALUES (?, ?, ?, ?, ?, date('now', 'localtime'))",
        name,
        lunch.ole_magnus,
        lunch.mathias,
        lunch.sander,
        lunch.place,
    )
    .execute(&state.pool)
    .await?;

    Ok(Redirect::to("/").into_response())
}

pub async fn delete_lunch(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Redirect, AppError> {
    sqlx::query!("UPDATE lunch SET is_deleted = TRUE WHERE id = ?", id)
        .execute(&state.pool)
        .await?;

    Ok(Redirect::to("/"))
}
