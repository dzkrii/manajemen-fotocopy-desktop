mod backup;
mod db;
mod google;
mod reports;
mod services;
mod settings;
mod stock;
mod transactions;

use std::sync::Mutex;
use tauri::Manager;

pub struct AppDb(pub Mutex<rusqlite::Connection>);



#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = rusqlite::Connection::open(dir.join("fotocopy.db"))?;
            db::initialize(&conn).map_err(std::io::Error::other)?;
            #[cfg(debug_assertions)]
            db::seed(&conn).map_err(std::io::Error::other)?;
            app.manage(AppDb(Mutex::new(conn)));
            let handle = app.handle().clone();
            google::start_auto_backup_scheduler(handle.clone());
            std::thread::spawn(move || {
                backup::startup_auto_backup(handle);
            });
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
            reports::report_daily,
            reports::report_range,
            settings::settings_get,
            settings::settings_save,
            backup::backup_export_dialog,
            backup::backup_import_dialog,
            backup::backup_auto_list,
            backup::backup_now,
            backup::backup_restore,
            google::google_status,
            google::google_sign_in,
            google::google_sign_out,
            google::google_set_auto_backup,
            google::cloud_backup_now,
            google::cloud_backup_list,
            google::cloud_backup_restore,
            google::cloud_backup_delete
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan aplikasi");
}
