use crate::{AppDb, db};
use tauri::State;
pub use fotocopy_core::reports::*;
#[tauri::command]
pub fn report_range(date_from: String, date_to: String, state: State<'_, AppDb>) -> Result<RangeReport, String> { report_range_db(&*db::conn(&state)?, &date_from, &date_to) }
#[tauri::command]
pub fn report_daily(date: String, state: State<'_, AppDb>) -> Result<DailyReport, String> { report_daily_db(&*db::conn(&state)?, &date) }
