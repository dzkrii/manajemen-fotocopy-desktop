use crate::AppDb;
use fotocopy_core::google as core;
pub use fotocopy_core::google::{CloudBackup, GoogleStatus};
use std::{path::PathBuf, time::Duration};
use tauri::{AppHandle, Manager};
fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn google_status(app: AppHandle) -> Result<GoogleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        core::google_status(&dir)
    })
    .await
    .map_err(|_| "Operasi Google gagal".to_string())?
}
#[tauri::command]
pub async fn google_sign_in(app: AppHandle) -> Result<GoogleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        core::google_sign_in(&dir, |url| {
            open::that(url).map_err(|_| "Browser tidak dapat dibuka".to_string())
        })
    })
    .await
    .map_err(|_| "Operasi Google gagal".to_string())?
}
#[tauri::command]
pub async fn google_sign_out(app: AppHandle) -> Result<GoogleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        core::google_sign_out(&dir)
    })
    .await
    .map_err(|_| "Operasi Google gagal".to_string())?
}
#[tauri::command]
pub async fn google_set_auto_backup(enabled: bool, app: AppHandle) -> Result<GoogleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        core::google_set_auto_backup(&dir, enabled)
    })
    .await
    .map_err(|_| "Operasi Google gagal".to_string())?
}
#[tauri::command]
pub async fn cloud_backup_now(app: AppHandle) -> Result<CloudBackup, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        core::cloud_backup_now(&dir, &app.state::<AppDb>().0)
    })
    .await
    .map_err(|_| "Operasi Google gagal".to_string())?
}
#[tauri::command]
pub async fn cloud_backup_list(app: AppHandle) -> Result<Vec<CloudBackup>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        core::cloud_backup_list(&dir)
    })
    .await
    .map_err(|_| "Operasi Google gagal".to_string())?
}
#[tauri::command]
pub async fn cloud_backup_delete(id: String, app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        core::cloud_backup_delete(&dir, &id)
    })
    .await
    .map_err(|_| "Operasi Google gagal".to_string())?
}
#[tauri::command]
pub async fn cloud_backup_restore(
    id: String,
    app: AppHandle,
) -> Result<fotocopy_core::backup::BackupInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        core::cloud_backup_restore(&dir, &app.state::<AppDb>().0, &id)
    })
    .await
    .map_err(|_| "Operasi Google gagal".to_string())?
}
pub fn start_auto_backup_scheduler(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            if let Ok(dir) = data_dir(&app) {
                let _ = core::auto_backup_if_due(&dir, &app.state::<AppDb>().0);
            }
            std::thread::sleep(Duration::from_secs(3 * 60 * 60));
        }
    });
}
