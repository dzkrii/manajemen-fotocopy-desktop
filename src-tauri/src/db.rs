use rusqlite::Connection;
use std::sync::MutexGuard;
pub use fotocopy_core::db::{initialize, seed};
pub fn conn<'a>(state: &'a crate::AppDb) -> Result<MutexGuard<'a, Connection>, String> {
    state.0.lock().map_err(|_| "Database sedang sibuk".to_string())
}
