mod db;
mod reports;
mod services;
mod stock;
mod transactions;

use std::sync::Mutex;
use tauri::Manager;

pub struct AppDb(pub Mutex<rusqlite::Connection>);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = rusqlite::Connection::open(dir.join("fotocopy.db"))?;
            db::initialize(&conn).map_err(std::io::Error::other)?;
            #[cfg(debug_assertions)]
            db::seed(&conn).map_err(std::io::Error::other)?;
            app.manage(AppDb(Mutex::new(conn)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            services::services_list,
            services::service_save,
            services::service_delete,
            stock::stock_list,
            stock::stock_save,
            stock::stock_delete,
            stock::stock_move,
            stock::stock_movements_list,
            transactions::transaction_create,
            transactions::transactions_list,
            transactions::transaction_get,
            transactions::transaction_void,
            reports::report_daily
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan aplikasi");
}
