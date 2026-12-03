use axum::Json;
use axum::extract::State;
use jiff::civil::{Date, Weekday};

use crate::domain;
use crate::route::AppError;
use crate::state::AppState;

#[derive(serde::Serialize, Default)]
pub struct Day {
    pub hmv_1_3: Vec<String>,
    pub hmv_5_9: Vec<String>,
}

#[derive(serde::Serialize, Default)]
pub struct WeeklyMenu {
    pub monday: Day,
    pub tuesday: Day,
    pub wednesday: Day,
    pub thursday: Day,
    pub friday: Day,
}

impl From<Vec<(Date, Vec<domain::Dish>)>> for WeeklyMenu {
    fn from(week: Vec<(Date, Vec<domain::Dish>)>) -> Self {
        let mut menu = WeeklyMenu::default();

        for (date, dishes) in week {
            let day = match date.weekday() {
                Weekday::Monday => &mut menu.monday,
                Weekday::Tuesday => &mut menu.tuesday,
                Weekday::Wednesday => &mut menu.wednesday,
                Weekday::Thursday => &mut menu.thursday,
                Weekday::Friday => &mut menu.friday,
                _ => continue, // Skip weekends
            };

            for dish in dishes {
                match dish.place {
                    Some(domain::Place::HMV13) => day.hmv_1_3.push(dish.name),
                    Some(domain::Place::HMV59) => day.hmv_5_9.push(dish.name),
                    _ => { /* Skip dishes without a place */ }
                }
            }
        }

        menu
    }
}

pub async fn lunches_week(State(state): State<AppState>) -> Result<Json<WeeklyMenu>, AppError> {
    let week = state.dish_repo.week().await?;
    Ok(Json(week.into()))
}
