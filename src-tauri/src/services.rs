use crate::{AppDb, db};
use tauri::State;
pub use fotocopy_core::services::*;

#[tauri::command]
pub fn services_list(include_inactive: bool, state: State<'_, AppDb>) -> Result<Vec<Service>, String> {
    fotocopy_core::services::services_list_db(&*db::conn(&state)?, include_inactive)
}
#[tauri::command]
pub fn service_save(input: ServiceInput, state: State<'_, AppDb>) -> Result<Service, String> {
    fotocopy_core::services::service_save_db(&*db::conn(&state)?, input)
}
#[tauri::command]
pub fn service_delete(id: String, state: State<'_, AppDb>) -> Result<(), String> {
    fotocopy_core::services::service_delete_db(&*db::conn(&state)?, id)
}
