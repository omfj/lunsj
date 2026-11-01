//! Contains the application state.

use crate::db::{DatabasePool, DishRepo, LunchRepo};

#[derive(Clone, Debug)]
pub struct AppState {
    pub lunch_repo: LunchRepo,
    pub dish_repo: DishRepo,
}

impl AppState {
    pub fn new(pool: DatabasePool) -> Self {
        let lunch_repo = LunchRepo::new(pool.clone());
        let dish_repo = DishRepo::new(pool);
        Self {
            lunch_repo,
            dish_repo,
        }
    }
}
