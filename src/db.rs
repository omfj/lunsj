//! Module for database connection and migration logic.

use std::str::FromStr;

use sqlx::sqlite::SqliteConnectOptions;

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
