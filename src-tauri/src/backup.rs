use crate::{AppDb, db};
use chrono::Local;
use std::{fs, path::{Path, PathBuf}};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
pub use fotocopy_core::backup::{BackupInfo, BackupFile, lock_backup, copy_db, validate_backup, info, validate_name};
fn app_db_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|p| p.join("fotocopy.db"))
        .map_err(|e| e.to_string())
}
fn backups_dir(app: &AppHandle) -> Result<PathBuf, String> {
    fotocopy_core::backup::backups_dir(&app.path().app_data_dir().map_err(|e| e.to_string())?)
}

fn create_auto(app: &AppHandle, state: &AppDb) -> Result<BackupFile, String> {
    fotocopy_core::backup::create_auto(&app.path().app_data_dir().map_err(|e| e.to_string())?, &state.0)
}
pub(crate) fn install_import(app: &AppHandle, state: &AppDb, source: &Path) -> Result<BackupInfo, String> {
    install_import_at(state, source, &app_db_path(app)?, &backups_dir(app)?)
}
pub(crate) fn install_import_at(state: &AppDb, source: &Path, target: &Path, backup_dir: &Path) -> Result<BackupInfo, String> {
    fotocopy_core::backup::install_import_at(&state.0, source, target, backup_dir)
}
pub(crate) fn install_import_at_locked(state: &AppDb, source: &Path, target: &Path, backup_dir: &Path) -> Result<BackupInfo, String> {
    fotocopy_core::backup::install_import_at_locked(&state.0, source, target, backup_dir)
}
#[tauri::command]
pub async fn backup_export_dialog(
    app: AppHandle,
    state: State<'_, AppDb>,
) -> Result<Option<BackupInfo>, String> {
    let default = format!("fotocopy-backup-{}.db", Local::now().format("%Y%m%d-%H%M"));
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_file_name(default)
        .save_file(move |p| {
            let _ = tx.send(p);
        });
    let Some(path) = rx.await.map_err(|_| "Dialog simpan gagal".to_string())? else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let _guard = lock_backup()?;
    let c = db::conn(&state)?;
    copy_db(&c, &path)?;
    Ok(Some(info(&path)?))
}
#[tauri::command]
pub async fn backup_import_dialog(
    app: AppHandle,
    state: State<'_, AppDb>,
) -> Result<Option<BackupInfo>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Database SQLite", &["db", "sqlite", "sqlite3"])
        .pick_file(move |p| {
            let _ = tx.send(p);
        });
    let Some(path) = rx.await.map_err(|_| "Dialog buka gagal".to_string())? else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    Ok(Some(install_import(&app, &state, &path)?))
}
#[tauri::command]
pub fn backup_auto_list(app: AppHandle) -> Result<Vec<BackupFile>, String> {
    fotocopy_core::backup::backup_auto_list(&app.path().app_data_dir().map_err(|e| e.to_string())?)
}
#[tauri::command]
pub fn backup_now(app: AppHandle, state: State<'_, AppDb>) -> Result<BackupFile, String> {
    create_auto(&app, &state)
}
#[tauri::command]
pub fn backup_restore(
    name: String,
    app: AppHandle,
    state: State<'_, AppDb>,
) -> Result<BackupInfo, String> {
    validate_name(&name)?;
    let path = backups_dir(&app)?.join(&name);
    if !path.is_file() {
        return Err("File backup tidak ditemukan".into());
    }
    install_import(&app, &state, &path)
}

pub fn startup_auto_backup(app: AppHandle) {
    let state_ptr = app.state::<AppDb>();
    let dir = backups_dir(&app).ok();
    let due = dir
        .and_then(|d| {
            fs::read_dir(d).ok().map(|it| {
                it.filter_map(Result::ok)
                    .filter(|e| e.file_name().to_string_lossy().starts_with("auto-"))
                    .filter_map(|e| e.metadata().ok()?.modified().ok())
                    .max()
            })
        })
        .flatten()
        .map(|t| t.elapsed().unwrap_or_default() > std::time::Duration::from_secs(86400))
        .unwrap_or(true);
    if due && let Err(e) = create_auto(&app, &state_ptr) {
        eprintln!("Backup otomatis gagal: {e}");
    }
}
