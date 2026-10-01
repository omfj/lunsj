//! Contains the application state.

use crate::db::DatabasePool;

#[derive(Clone, Debug)]
pub struct AppState {
    pub pool: DatabasePool,
}

impl AppState {
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }
}
