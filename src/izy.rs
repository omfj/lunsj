//! Syncs the canteen menu from Izy, the app the canteens post their dishes in.

use std::collections::HashMap;
use std::time::Duration;

use jiff::{Timestamp, ToSpan, civil::Date};
use serde::Deserialize;

use crate::domain::{Dish, Place, YearMonthDay};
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
    async fn fetch_week(&self, week: u32) -> anyhow::Result<HashMap<YearMonthDay, Vec<Dish>>> {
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

/// Stores the full current workweek, rewriting only the days that changed.
///
/// Izy is the source of truth for those days, so a day it has no dishes for is cleared.
/// Past days are included so the weekly menu stays complete.
pub async fn sync(state: &AppState, izy_client: &IzyClient) -> anyhow::Result<()> {
    let days = days_to_sync(jiff::ZonedDateTime::now().date());
    if let Some(first) = days.first() {
        let mut menus = izy_client
            .fetch_week(u32::try_from(first.iso_week_date().week()).unwrap())
            .await?;
        for day in days {
            let date = YearMonthDay::from(day);
            let day_dishes = menus.remove(&date).unwrap_or_default();
            if state.dish_repo.replace_day(&date, &day_dishes).await? {
                tracing::info!("updated menu for {date}");
            }
        }
    }
    state.kv_repo.set_last_sync(Timestamp::now()).await?;
    Ok(())
}

/// Monday through Friday of the week containing `today`, including on weekends.
fn days_to_sync(today: Date) -> Vec<Date> {
    let monday = today - i64::from(today.weekday().to_monday_zero_offset()).days();
    monday.series(1.day()).take(5).collect()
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
    date: YearMonthDay,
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
    fn into_dishes_by_date(self) -> HashMap<YearMonthDay, Vec<Dish>> {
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
    fn syncs_the_whole_workweek() {
        let day = |s: &str| s.parse::<Date>().unwrap();
        let expected: Vec<_> = day("2026-11-02").series(1.day()).take(5).collect();
        for today in day("2026-11-02").series(1.day()).take(7) {
            assert_eq!(days_to_sync(today), expected);
        }
        assert_eq!(days_to_sync(day("2027-01-01"))[0], day("2026-12-28"));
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

        let friday: YearMonthDay = "2026-10-30".parse().unwrap();
        let saturday: YearMonthDay = "2026-10-31".parse().unwrap();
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
