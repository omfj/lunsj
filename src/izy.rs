//! Syncs the canteen menu from Izy, the app the canteens post their dishes in.

use std::collections::HashMap;
use std::time::Duration;

use chrono::Datelike as _;
use serde::Deserialize;

use crate::domain::{Date, Dish, Place};
use crate::state::AppState;

const DISHES_URL: &str = "https://api.izy.as/api/dishes";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// How long to wait before trying again when a sync fails.
const RETRY_AFTER: Duration = Duration::from_hours(1);

/// How often the menu is synced.
const SYNC_EVERY: Duration = Duration::from_hours(6);
/// How far each sync may land before or after [`SYNC_EVERY`], so they don't all hit Izy on the
/// same schedule.
const SYNC_JITTER: Duration = Duration::from_mins(20);

/// Izy's IDs for the canteens, as listed in each menu's `canteen_id`.
const CANTEENS: [(i64, Place); 2] = [(2_036_322, Place::HMV13), (2_036_323, Place::HMV59)];

#[derive(Debug, Clone)]
pub struct IzyClient {
    http: reqwest::Client,
    building_id: String,
}

impl IzyClient {
    pub fn new(building_id: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .expect("unable to build HTTP client");
        Self { http, building_id }
    }

    /// Fetches both canteens' menus for an ISO `week`, keyed by date.
    ///
    /// Izy treats `week` as a week of the current year, and ignores a `year` parameter.
    async fn fetch_week(&self, week: u32) -> anyhow::Result<HashMap<Date, Vec<Dish>>> {
        let response: Response = self
            .http
            .get(format!("{DISHES_URL}?week={week}"))
            .header("building-id", &self.building_id)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(response.into_dishes_by_date())
    }
}

/// Syncs the menu now, then again every [`SYNC_EVERY`] ± [`SYNC_JITTER`]. Runs forever.
pub async fn sync_forever(state: AppState, izy_client: IzyClient) {
    loop {
        let wait = match sync(&state, &izy_client).await {
            Ok(()) => until_next_sync(),
            Err(err) => {
                tracing::warn!("unable to sync menu from Izy: {err:#}");
                RETRY_AFTER
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// Stores the menus from today through Friday, rewriting only the days that changed.
///
/// Izy is the source of truth for those days, so a day it has no dishes for is cleared.
/// On weekends there's nothing left of the week, so nothing is fetched.
pub async fn sync(state: &AppState, izy_client: &IzyClient) -> anyhow::Result<()> {
    let days = days_to_sync(chrono::Local::now().date_naive());
    if let Some(first) = days.first() {
        let mut menus = izy_client.fetch_week(first.iso_week().week()).await?;
        for day in days {
            let date = Date::from(day);
            let day_dishes = menus.remove(&date).unwrap_or_default();
            if state.dish_repo.replace_day(&date, &day_dishes).await? {
                tracing::info!("updated menu for {date}");
            }
        }
    }
    state.kv_repo.set_last_sync(chrono::Utc::now()).await?;
    Ok(())
}

/// The days from `today` through Friday of the same week, or none on weekends.
fn days_to_sync(today: chrono::NaiveDate) -> Vec<chrono::NaiveDate> {
    today
        .iter_days()
        .take_while(|day| day.weekday().number_from_monday() <= 5)
        .collect()
}

/// [`SYNC_EVERY`], moved by a random amount of up to [`SYNC_JITTER`] in either direction.
fn until_next_sync() -> Duration {
    let (every, jitter) = (SYNC_EVERY.as_secs(), SYNC_JITTER.as_secs());
    Duration::from_secs(fastrand::u64(every - jitter..=every + jitter))
}

#[derive(Debug, Deserialize)]
struct Response {
    /// Keyed by weekday name, plus a `week` number we don't need.
    body: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct Day {
    date: Date,
    menus: Vec<Menu>,
}

#[derive(Debug, Deserialize)]
struct Menu {
    canteen_id: i64,
    dishes: Vec<RawDish>,
}

#[derive(Debug, Deserialize)]
struct RawDish {
    id: i64,
    name: String,
    position: i64,
}

impl Response {
    fn into_dishes_by_date(self) -> HashMap<Date, Vec<Dish>> {
        self.body
            .into_values()
            .filter_map(|value| serde_json::from_value::<Day>(value).ok())
            .map(|day| {
                let dishes = day
                    .menus
                    .into_iter()
                    .flat_map(|menu| {
                        let place = place_from_canteen(menu.canteen_id);
                        menu.dishes
                            .into_iter()
                            .filter(|dish| !is_announcement(&dish.name))
                            .map(move |dish| Dish {
                                izy_id: dish.id,
                                name: dish.name.trim().to_string(),
                                place,
                                position: dish.position,
                            })
                    })
                    .collect();
                (day.date, dishes)
            })
            .collect()
    }
}

fn place_from_canteen(canteen_id: i64) -> Option<Place> {
    CANTEENS
        .into_iter()
        .find(|(id, _)| *id == canteen_id)
        .map(|(_, place)| place)
}

/// The canteens sometimes post notices as dishes, written in all caps.
fn is_announcement(name: &str) -> bool {
    name.chars().any(char::is_alphabetic) && !name.chars().any(char::is_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_sync_is_within_the_jitter() {
        for _ in 0..1000 {
            let wait = until_next_sync();
            assert!(wait.abs_diff(SYNC_EVERY) <= SYNC_JITTER);
        }
    }

    #[test]
    fn syncs_today_through_friday() {
        let day = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let days = |today: &str| days_to_sync(day(today));

        // 2026-11-04 is a Wednesday.
        assert_eq!(
            days("2026-11-04"),
            vec![day("2026-11-04"), day("2026-11-05"), day("2026-11-06")]
        );
        assert_eq!(days("2026-11-06"), vec![day("2026-11-06")]);
        assert_eq!(days("2026-11-02").len(), 5);
        assert_eq!(days("2026-11-07"), vec![]);
        assert_eq!(days("2026-11-08"), vec![]);
    }

    #[test]
    fn parses_week() {
        let json = r#"{
            "body": {
                "week": 44,
                "Friday": {
                    "date": "2026-10-30",
                    "menus": [
                        {
                            "canteen_id": 2036322,
                            "canteen_name": "LILLE KANTINE-HMV 1-3",
                            "dishes": [
                                {"id": 1, "name": "Pinsa med pepperoni", "position": 0, "food_allergen_labels": []}
                            ]
                        },
                        {
                            "canteen_id": 2036323,
                            "canteen_name": "STORE KANTINE-HMV 5-9",
                            "dishes": [
                                {"id": 3, "name": "HALLOWEEN I KANTINA- KLE DEG UT", "position": 0, "food_allergen_labels": []},
                                {"id": 4, "name": "Blodsuppe (borscht)", "position": 1, "food_allergen_labels": []}
                            ]
                        }
                    ]
                },
                "Saturday": {"date": "2026-10-31", "menus": []}
            },
            "status": {"code": "ok"}
        }"#;
        let response: Response = serde_json::from_str(json).unwrap();
        let days = response.into_dishes_by_date();

        let friday: Date = "2026-10-30".parse().unwrap();
        let saturday: Date = "2026-10-31".parse().unwrap();
        assert_eq!(
            days[&friday],
            vec![
                Dish {
                    izy_id: 1,
                    name: "Pinsa med pepperoni".into(),
                    place: Some(Place::HMV13),
                    position: 0,
                },
                Dish {
                    izy_id: 4,
                    name: "Blodsuppe (borscht)".into(),
                    place: Some(Place::HMV59),
                    position: 1,
                },
            ]
        );
        assert_eq!(days[&saturday], vec![]);
    }
}
