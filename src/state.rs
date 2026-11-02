//! Contains the application state.

use crate::db::{DatabasePool, DishRepo, KeyValueRepo, LunchRepo};
use crate::izy;

#[derive(Clone, Debug)]
pub struct AppState {
    pub lunch_repo: LunchRepo,
    pub dish_repo: DishRepo,
    pub kv_repo: KeyValueRepo,
    pub izy_client: Option<izy::IzyClient>,
}

impl AppState {
    pub fn new(pool: DatabasePool, building_id: Option<String>) -> Self {
        let lunch_repo = LunchRepo::new(pool.clone());
        let dish_repo = DishRepo::new(pool.clone());
        let kv_repo = KeyValueRepo::new(pool);
        let izy_client = building_id.map(izy::IzyClient::new);
        Self {
            lunch_repo,
            dish_repo,
            kv_repo,
            izy_client,
        }
    }
}
