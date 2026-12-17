use crate::{AppDb, db};
use tauri::State;
pub use fotocopy_core::stock::*;
#[tauri::command]
pub fn stock_list(state: State<'_, AppDb>) -> Result<Vec<StockItem>, String> { stock_list_db(&*db::conn(&state)?) }
#[tauri::command]
pub fn stock_save(input: StockItemInput, state: State<'_, AppDb>) -> Result<StockItem, String> { stock_save_db(&*db::conn(&state)?, input) }
#[tauri::command]
pub fn stock_delete(id: String, state: State<'_, AppDb>) -> Result<(), String> { stock_delete_db(id, &*db::conn(&state)?) }
#[tauri::command]
pub fn stock_move(input: MoveInput, state: State<'_, AppDb>) -> Result<StockItem, String> { stock_move_db(input, &*db::conn(&state)?) }
#[tauri::command]
pub fn stock_movements_list(stock_item_id: Option<String>, limit: Option<i64>, state: State<'_, AppDb>) -> Result<Vec<StockMovement>, String> { stock_movements_list_db(stock_item_id, limit, &*db::conn(&state)?) }
