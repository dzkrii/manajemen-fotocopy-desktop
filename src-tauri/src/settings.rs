use crate::{AppDb, db};
use tauri::State;
pub use fotocopy_core::settings::*;
#[tauri::command]
pub fn settings_get(state: State<'_, AppDb>) -> Result<Settings, String> { settings_get_db(&*db::conn(&state)?) }
#[tauri::command]
pub fn settings_save(input: SettingsInput, state: State<'_, AppDb>) -> Result<Settings, String> { settings_save_db(&*db::conn(&state)?, input) }
