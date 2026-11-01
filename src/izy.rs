//! Syncs the canteen menu from Izy, the app the canteens post their dishes in.

use std::collections::HashMap;
use std::time::Duration;

use chrono::Datelike as _;
use serde::Deserialize;

use crate::db::DishRepo;
use crate::domain::{Date, Dish, Place};

const DISHES_URL: &str = "https://api.izy.as/api/dishes";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// How long to wait before trying again when a sync fails.
const RETRY_AFTER: Duration = Duration::from_hours(1);

/// The local time of day the menu is synced, before anyone's thinking about lunch.
const SYNC_AT: chrono::NaiveTime = chrono::NaiveTime::from_hms_opt(6, 0, 0).expect("valid time");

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

/// Syncs the menu now, then again every morning at [`SYNC_AT`]. Runs forever.
pub async fn sync_forever(izy: IzyClient, dishes: DishRepo) {
    loop {
        let wait = match sync(&izy, &dishes).await {
            Ok(()) => until_next_sync(),
            Err(err) => {
                tracing::warn!("unable to sync menu from Izy: {err:#}");
                RETRY_AFTER
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// Stores this week's and next week's menus, rewriting only the days that changed.
///
/// Days without any dishes are left alone, so a menu that isn't posted yet, or a hiccup at
/// Izy, never wipes what we already have.
async fn sync(izy: &IzyClient, dishes: &DishRepo) -> anyhow::Result<()> {
    let today = chrono::Local::now().date_naive();
    let weeks = [today, today + chrono::Days::new(7)].map(|day| day.iso_week().week());

    for week in weeks {
        for (date, day_dishes) in izy.fetch_week(week).await? {
            if day_dishes.is_empty() {
                continue;
            }
            if dishes.replace_day(&date, &day_dishes).await? {
                tracing::info!("updated menu for {date}");
            }
        }
    }
    Ok(())
}

fn until_next_sync() -> Duration {
    let now = chrono::Local::now().naive_local();
    (next_sync_after(now) - now).to_std().unwrap_or(RETRY_AFTER)
}

/// The first [`SYNC_AT`] after `now`: later today, or else tomorrow.
fn next_sync_after(now: chrono::NaiveDateTime) -> chrono::NaiveDateTime {
    let today = now.date().and_time(SYNC_AT);
    if now < today {
        today
    } else {
        today + chrono::Days::new(1)
    }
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
    fn next_sync_is_the_coming_six_oclock() {
        let at = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        assert_eq!(
            next_sync_after(at("2026-11-02 05:59")),
            at("2026-11-02 06:00")
        );
        assert_eq!(
            next_sync_after(at("2026-11-02 06:00")),
            at("2026-11-03 06:00")
        );
        assert_eq!(
            next_sync_after(at("2026-11-02 17:30")),
            at("2026-11-03 06:00")
        );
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
