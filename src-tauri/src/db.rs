use rusqlite::Connection;
use std::sync::MutexGuard;
pub use fotocopy_core::db::{id, initialize, latest_migration_version, local_date, local_date_at, local_date_for, local_day_bounds, local_day_bounds_at, now, seed, Error};
pub fn conn<'a>(state: &'a crate::AppDb) -> Result<MutexGuard<'a, Connection>, String> {
    state.0.lock().map_err(|_| "Database sedang sibuk".to_string())
}
