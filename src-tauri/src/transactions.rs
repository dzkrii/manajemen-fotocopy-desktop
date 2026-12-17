use crate::{AppDb, db};
use tauri::State;
pub use fotocopy_core::transactions::*;
#[tauri::command]
pub fn transaction_create(input: CreateInput, state: State<'_, AppDb>) -> Result<Transaction, String> { transaction_create_db(&mut *db::conn(&state)?, input) }
#[tauri::command]
pub fn transaction_get(id: String, state: State<'_, AppDb>) -> Result<Transaction, String> { get(&*db::conn(&state)?, &id, true) }
#[tauri::command]
pub fn transactions_list(filter: Filter, state: State<'_, AppDb>) -> Result<Vec<Transaction>, String> { transactions_list_db(&*db::conn(&state)?, filter) }
#[tauri::command]
pub fn transaction_void(id: String, reason: Option<String>, state: State<'_, AppDb>) -> Result<Transaction, String> { transaction_void_db(&mut *db::conn(&state)?, id, reason) }
