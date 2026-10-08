//! Contains the application state.

use crate::db::{DatabasePool, LunchRepo};

#[derive(Clone, Debug)]
pub struct AppState {
    pub lunch_repo: LunchRepo,
}

impl AppState {
    pub fn new(pool: DatabasePool) -> Self {
        let lunch_repo = LunchRepo::new(pool);
        Self { lunch_repo }
    }
}
