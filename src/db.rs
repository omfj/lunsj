//! Module for database connection and migration logic.

use std::str::FromStr;

use jiff::{Timestamp, ToSpan, civil::Date};
use sqlx::sqlite::SqliteConnectOptions;

use crate::domain::{Dish, Lunch, LunchForm, Place, Score, YearMonthDay};

/// Re-export the `sqlx::SqlitePool` type as `Pool` for convenience.
pub type DatabasePool = sqlx::SqlitePool;

/// Connect to the database and run the migrations. Returns a connection pool to the database.
///
/// # Panics
///
/// Panics when:
///
/// - The connection to the database cannot be established.
/// - The migrations cannot be run successfully.
pub async fn connect(database_url: &str) -> DatabasePool {
    let options = SqliteConnectOptions::from_str(database_url)
        .expect("invalid DATABASE_URL")
        .create_if_missing(true);

    let pool = sqlx::SqlitePool::connect_with(options)
        .await
        .expect("unable to connect to database");

    sqlx::migrate!()
        .run(&pool)
        .await
        .expect("unable to run migrations");

    pool
}

#[derive(Debug, Clone)]
pub struct LunchRepo {
    pool: DatabasePool,
}

impl LunchRepo {
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }

    /// Fetch all the lunches from the database, ordered by date descending.
    pub async fn all(&self) -> Result<Vec<Lunch>, sqlx::Error> {
        sqlx::query_as!(
            Lunch,
            r#"
            SELECT
                id AS "id!",
                name AS "name!",
                ole_magnus AS "ole_magnus: Score",
                mathias AS "mathias: Score",
                sander AS "sander: Score",
                place AS "place: Place",
                date AS "date!: YearMonthDay"
            FROM
                lunch
            WHERE
                NOT is_deleted
            ORDER BY
                date DESC, id DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }

    /// Create a new lunch.
    pub async fn create(&self, lunch: &LunchForm) -> Result<(), sqlx::Error> {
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
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Get a lunch by its ID.
    pub async fn by_id(&self, id: i64) -> Result<Option<Lunch>, sqlx::Error> {
        sqlx::query_as!(
            Lunch,
            r#"
            SELECT
                id AS "id!",
                name AS "name!",
                ole_magnus AS "ole_magnus: Score",
                mathias AS "mathias: Score",
                sander AS "sander: Score",
                place AS "place: Place",
                date AS "date!: YearMonthDay"
            FROM
                lunch
            WHERE
                id = ? AND NOT is_deleted"#,
            id,
        )
        .fetch_optional(&self.pool)
        .await
    }

    /// Delete a lunch by its ID (soft delete).
    pub async fn delete(&self, id: i64) -> Result<(), sqlx::Error> {
        sqlx::query!("UPDATE lunch SET is_deleted = TRUE WHERE id = ?", id)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    /// Update a lunch by its ID.
    pub async fn update(&self, id: i64, lunch: LunchForm) -> Result<(), sqlx::Error> {
        let name = lunch.name.trim();
        let date = lunch.date.to_string();

        sqlx::query!(
            r#"
            UPDATE
                lunch
            SET
                name = ?, ole_magnus = ?, mathias = ?,
                sander = ?, place = ?, date = ?
            WHERE
                id = ? AND NOT is_deleted
            "#,
            name,
            lunch.ole_magnus,
            lunch.mathias,
            lunch.sander,
            lunch.place,
            date,
            id,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct DishRepo {
    pool: DatabasePool,
}

impl DishRepo {
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }

    /// Today's dishes, grouped by place and in menu order.
    pub async fn today(&self) -> Result<Vec<Dish>, sqlx::Error> {
        sqlx::query_as!(
            Dish,
            r#"
            SELECT
                izy_id AS "izy_id!",
                name AS "name!",
                place AS "place: Place",
                position AS "position!"
            FROM
                dish
            WHERE
                date = date('now', 'localtime')
            ORDER BY
                place, position, id
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }

    /// The complete current workweek, including days without a published menu.
    pub async fn week(&self) -> Result<Vec<(Date, Vec<Dish>)>, sqlx::Error> {
        let today = jiff::ZonedDateTime::now().date();
        let monday = today - i64::from(today.weekday().to_monday_zero_offset()).days();
        let mut week = Vec::new();
        for day in monday.series(1.day()).take(5) {
            let date = day.to_string();
            let rows = sqlx::query!(
                r#"
                SELECT
                    izy_id AS "izy_id!",
                    name AS "name!",
                    place AS "place: Place",
                    position AS "position!"
                FROM
                    dish
                WHERE
                    date = ?
                ORDER BY
                    place, position, id
                "#,
                date,
            )
            .fetch_all(&self.pool)
            .await?;
            let dishes = rows
                .into_iter()
                .map(|row| Dish {
                    izy_id: row.izy_id,
                    name: row.name,
                    place: row.place,
                    position: row.position,
                })
                .collect();
            week.push((day, dishes));
        }
        Ok(week)
    }

    /// Replaces the dishes on `date` with `dishes`, unless they're the same already.
    ///
    /// Returns whether anything changed.
    pub async fn replace_day(
        &self,
        date: &YearMonthDay,
        dishes: &[Dish],
    ) -> Result<bool, sqlx::Error> {
        let date = date.to_string();
        let mut tx = self.pool.begin().await?;

        let existing = sqlx::query_as!(
            Dish,
            r#"
            SELECT
                izy_id AS "izy_id!",
                name AS "name!",
                place AS "place: Place",
                position AS "position!"
            FROM
                dish
            WHERE
                date = ?
            ORDER BY
                id
            "#,
            date,
        )
        .fetch_all(&mut *tx)
        .await?;
        if existing == dishes {
            return Ok(false);
        }

        sqlx::query!("DELETE FROM dish WHERE date = ?", date)
            .execute(&mut *tx)
            .await?;
        for dish in dishes {
            sqlx::query!(
                "INSERT INTO dish (izy_id, name, place, position, date) VALUES (?, ?, ?, ?, ?)",
                dish.izy_id,
                dish.name,
                dish.place,
                dish.position,
                date,
            )
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(true)
    }
}

#[derive(Debug, Clone)]
pub struct KeyValueRepo {
    pool: DatabasePool,
}

impl KeyValueRepo {
    const LAST_MANUAL_REFRESH_KEY: &'static str = "last_manual_refresh";
    const LAST_SYNC_KEY: &'static str = "last_sync";

    /// Create a new key-value repository.
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }

    /// When the menu was last refreshed by hand, if ever.
    pub async fn last_manual_refresh(&self) -> Result<Option<Timestamp>, sqlx::Error> {
        self.get_time(Self::LAST_MANUAL_REFRESH_KEY).await
    }

    /// Records that the menu was refreshed by hand at `at`.
    pub async fn set_last_manual_refresh(&self, at: Timestamp) -> Result<(), sqlx::Error> {
        self.set_time(Self::LAST_MANUAL_REFRESH_KEY, at).await
    }

    /// Records that the menu was refreshed by hand now.
    pub async fn set_last_manual_refresh_now(&self) -> Result<(), sqlx::Error> {
        self.set_last_manual_refresh(Timestamp::now()).await
    }

    /// When the menu was last synced from Izy, by hand or on schedule, if ever.
    pub async fn last_sync(&self) -> Result<Option<Timestamp>, sqlx::Error> {
        self.get_time(Self::LAST_SYNC_KEY).await
    }

    /// Records that the menu was synced from Izy at `at`.
    pub async fn set_last_sync(&self, at: Timestamp) -> Result<(), sqlx::Error> {
        self.set_time(Self::LAST_SYNC_KEY, at).await
    }

    /// Get a time value from the key-value store, if it exists.
    async fn get_time(&self, key: &str) -> Result<Option<Timestamp>, sqlx::Error> {
        let value = self.get(key).await?;
        Ok(value.and_then(|value| value.parse::<Timestamp>().ok()))
    }

    /// Set a time value in the key-value store.
    async fn set_time(&self, key: &str, at: Timestamp) -> Result<(), sqlx::Error> {
        self.set(key, &at.to_string()).await
    }

    /// Get a string value from the key-value store, if it exists.
    async fn get(&self, key: &str) -> Result<Option<String>, sqlx::Error> {
        let row = sqlx::query!("SELECT value FROM kv WHERE key = ?", key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.and_then(|row| row.value))
    }

    /// Set a string value in the key-value store.
    async fn set(&self, key: &str, value: &str) -> Result<(), sqlx::Error> {
        sqlx::query!(
            r#"
            INSERT INTO kv (key, value, created_at, updated_at)
            VALUES (?, ?, datetime('now'), datetime('now'))
            ON CONFLICT (key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at
            "#,
            key,
            value,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
