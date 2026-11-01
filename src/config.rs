//! Configuration module for the application.

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
    /// The Izy building to fetch the canteen menu for. The menu is hidden when unset.
    pub izy_building_id: Option<String>,
}

impl Config {
    /// Load the application configuration from environment variables.
    ///
    /// # Panics
    ///
    /// When a required environment variable is not set.
    pub fn from_env() -> Self {
        let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
        let port = std::env::var("PORT")
            .unwrap_or_else(|_| "3000".to_string())
            .parse::<u16>()
            .expect("PORT must be a valid u16");
        let izy_building_id = std::env::var("IZY_BUILDING_ID")
            .ok()
            .filter(|id| !id.trim().is_empty());
        Self {
            database_url,
            port,
            izy_building_id,
        }
    }
}
