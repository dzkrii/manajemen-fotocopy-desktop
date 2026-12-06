use crate::{AppDb, db};
use chrono::{DateTime, Local};
use rusqlite::{Connection, backup::Backup};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

static BACKUP_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
pub(crate) fn lock_backup() -> Result<MutexGuard<'static, ()>, String> {
    BACKUP_LOCK
        .get_or_init(|| Mutex::new(()))
        .try_lock()
        .map_err(|_| "Cadangan sedang berjalan".to_string())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub path: String,
    pub size_bytes: u64,
    pub created_at: String,
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub name: String,
    pub size_bytes: u64,
    pub created_at: String,
}

fn app_db_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|p| p.join("fotocopy.db"))
        .map_err(|e| e.to_string())
}
fn backups_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let p = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("backups");
    fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    Ok(p)
}
fn stamp() -> String {
    Local::now().format("%Y%m%d-%H%M%S-%3f").to_string()
}
struct ImportTemp(PathBuf);
impl Drop for ImportTemp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        for suffix in ["-wal", "-shm"] {
            let mut sidecar = self.0.as_os_str().to_os_string();
            sidecar.push(suffix);
            let _ = fs::remove_file(PathBuf::from(sidecar));
        }
    }
}
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}
fn info(path: &Path) -> Result<BackupInfo, String> {
    let m = fs::metadata(path).map_err(|e| e.to_string())?;
    let created = m
        .modified()
        .ok()
        .map(DateTime::<chrono::Utc>::from)
        .unwrap_or_else(chrono::Utc::now)
        .to_rfc3339();
    Ok(BackupInfo {
        path: path.to_string_lossy().into_owned(),
        size_bytes: m.len(),
        created_at: created,
    })
}
pub(crate) fn copy_db(src: &Connection, dst: &Path) -> Result<(), String> {
    if dst.exists() {
        fs::remove_file(dst).map_err(|e| e.to_string())?
    }
    let mut out = Connection::open(dst).map_err(|e| e.to_string())?;
    Backup::new(src, &mut out)
        .map_err(|e| e.to_string())?
        .run_to_completion(5, std::time::Duration::from_millis(100), None)
        .map_err(|e| e.to_string())?;
    let integrity: String = out
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if integrity != "ok" {
        return Err("Integritas file backup gagal".into());
    }
    Ok(())
}
fn create_auto(app: &AppHandle, state: &AppDb) -> Result<BackupFile, String> {
    let _guard = lock_backup()?;
    let dir = backups_dir(app)?;
    let path = dir.join(format!("auto-{}.db", stamp()));
    let c = db::conn(state)?;
    copy_db(&c, &path)?;
    let inf = info(&path)?;
    rotate(&dir, 14)?;
    Ok(BackupFile {
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        size_bytes: inf.size_bytes,
        created_at: inf.created_at,
    })
}
fn rotate(dir: &Path, keep: usize) -> Result<(), String> {
    let mut files = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter(|e| {
            e.path().extension().is_some_and(|x| x == "db")
                && e.file_name().to_string_lossy().starts_with("auto-")
        })
        .collect::<Vec<_>>();
    files.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
    let remove = files.len().saturating_sub(keep);
    for e in files.into_iter().take(remove) {
        fs::remove_file(e.path()).map_err(|e| e.to_string())?
    }
    Ok(())
}
fn rotate_safety(dir: &Path, keep: usize) -> Result<(), String> {
    let mut files = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter(|e| {
            e.path().extension().is_some_and(|x| x == "db")
                && e.file_name()
                    .to_string_lossy()
                    .starts_with("safety-before-import-")
        })
        .collect::<Vec<_>>();
    files.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
    let remove = files.len().saturating_sub(keep);
    for e in files.into_iter().take(remove) {
        fs::remove_file(e.path()).map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn validate_name(name: &str) -> Result<(), String> {
    if !safe_name(name) || Path::new(name).components().count() != 1 {
        return Err("Nama backup tidak valid".into());
    }
    Ok(())
}
pub(crate) fn validate_backup(path: &Path) -> Result<(), String> {
    let c = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "File backup bukan database SQLite yang sah".to_string())?;
    let integrity: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|_| "File backup tidak dapat diperiksa".to_string())?;
    if integrity != "ok" {
        return Err("Integritas file backup gagal".into());
    }
    let has:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_migrations')",[],|r|r.get(0)).map_err(|_|"File backup tidak memiliki versi migrasi".to_string())?;
    if !has {
        return Err("File backup tidak memiliki versi migrasi".into());
    }
    let ver: Option<String> = c
        .query_row("SELECT max(version) FROM schema_migrations", [], |r| {
            r.get(0)
        })
        .map_err(|_| "Versi migrasi backup tidak valid".to_string())?;
    if ver.as_deref().unwrap_or("0000") > db::latest_migration_version() {
        return Err("Versi backup lebih baru daripada aplikasi ini".into());
    }
    Ok(())
}
pub(crate) fn install_import(
    app: &AppHandle,
    state: &AppDb,
    source: &Path,
) -> Result<BackupInfo, String> {
    let target = app_db_path(app)?;
    let backup_dir = backups_dir(app)?;
    install_import_at(state, source, &target, &backup_dir)
}

pub(crate) fn install_import_at(
    state: &AppDb,
    source: &Path,
    target: &Path,
    backup_dir: &Path,
) -> Result<BackupInfo, String> {
    let _guard = lock_backup()?;
    install_import_at_locked(state, source, target, backup_dir)
}

pub(crate) fn install_import_at_locked(
    state: &AppDb,
    source: &Path,
    target: &Path,
    backup_dir: &Path,
) -> Result<BackupInfo, String> {
    validate_backup(source)?;
    let parent = target.parent().ok_or("Lokasi database tidak valid")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    fs::create_dir_all(backup_dir).map_err(|e| e.to_string())?;
    let temp = parent.join(format!("import-{}.tmp.db", stamp()));
    let _temp_cleanup = ImportTemp(temp.clone());
    fs::copy(source, &temp).map_err(|e| e.to_string())?;
    validate_backup(&temp)?;
    {
        let c = Connection::open(&temp).map_err(|e| e.to_string())?;
        db::initialize(&c).map_err(|e| e.to_string())?;
    }
    let safety = backup_dir.join(format!("safety-before-import-{}.db", stamp()));
    {
        let active = db::conn(state)?;
        copy_db(&active, &safety)?;
    }
    rotate_safety(backup_dir, 5)?;
    let old = target.with_extension("db.previous");
    if old.exists() {
        fs::remove_file(&old).map_err(|e| e.to_string())?
    }
    let mut active = state
        .0
        .lock()
        .map_err(|_| "Database sedang sibuk".to_string())?;
    let previous_connection = std::mem::replace(
        &mut *active,
        Connection::open_in_memory().map_err(|e| e.to_string())?,
    );
    drop(active);
    drop(previous_connection);
    if target.exists()
        && let Err(e) = fs::rename(target, &old)
    {
        let restored = Connection::open(target)
            .map_err(|restore| format!("{}; database lama gagal dibuka ulang: {}", e, restore))?;
        *state
            .0
            .lock()
            .map_err(|_| "Database sedang sibuk".to_string())? = restored;
        return Err(e.to_string());
    }
    if let Err(e) = fs::rename(&temp, target) {
        if old.exists() {
            let _ = fs::rename(&old, target);
        }
        let restored = Connection::open(target)
            .map_err(|restore| format!("{}; database lama gagal dibuka ulang: {}", e, restore))?;
        *state
            .0
            .lock()
            .map_err(|_| "Database sedang sibuk".to_string())? = restored;
        return Err(e.to_string());
    }
    let reopened = match Connection::open(target).and_then(|c| {
        db::initialize(&c).map_err(|e| {
            rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(e)))
        })?;
        Ok(c)
    }) {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_file(target);
            if old.exists() {
                let _ = fs::rename(&old, target);
            }
            let restored = Connection::open(target).map_err(|restore| {
                format!("{}; database lama gagal dibuka ulang: {}", e, restore)
            })?;
            *state
                .0
                .lock()
                .map_err(|_| "Database sedang sibuk".to_string())? = restored;
            return Err(e.to_string());
        }
    };
    let mut active = state
        .0
        .lock()
        .map_err(|_| "Database sedang sibuk".to_string())?;
    *active = reopened;
    let _ = fs::remove_file(old);
    info(target)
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
    let dir = backups_dir(&app)?;
    let mut out = vec![];
    for e in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let p = e.path();
        if p.extension().is_some_and(|x| x == "db")
            && p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .starts_with("auto-")
        {
            let x = info(&p)?;
            out.push(BackupFile {
                name: e.file_name().to_string_lossy().into_owned(),
                size_bytes: x.size_bytes,
                created_at: x.created_at,
            })
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(out)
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_import_round_trip_and_validation() {
        let dir = tempfile::tempdir().unwrap();
        let exported = dir.path().join("export.db");
        let source = Connection::open_in_memory().unwrap();
        db::initialize(&source).unwrap();
        crate::settings::settings_save_db(
            &source,
            crate::settings::Settings {
                store_name: "Backup source".into(),
                store_address: "A".into(),
                store_phone: "123".into(),
            },
        )
        .unwrap();
        copy_db(&source, &exported).unwrap();
        let latest: String = Connection::open(&exported)
            .unwrap()
            .query_row("SELECT max(version) FROM schema_migrations", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(latest, db::latest_migration_version());
        validate_backup(&exported).unwrap();
        let target_path = dir.path().join("target.db");
        let target = Connection::open(&target_path).unwrap();
        db::initialize(&target).unwrap();
        let imported = Connection::open(&exported).unwrap();
        let mut dst = Connection::open(&target_path).unwrap();
        Backup::new(&imported, &mut dst)
            .unwrap()
            .run_to_completion(5, std::time::Duration::from_millis(5), None)
            .unwrap();
        assert_eq!(
            crate::settings::settings_get_db(&dst).unwrap().store_name,
            "Backup source"
        );
        let bad = dir.path().join("not-sqlite.db");
        fs::write(&bad, b"invalid").unwrap();
        assert!(validate_backup(&bad).is_err());
        let newer = dir.path().join("newer.db");
        let c = Connection::open(&newer).unwrap();
        db::initialize(&c).unwrap();
        let newer_version = format!(
            "{:0width$}",
            db::latest_migration_version().parse::<u32>().unwrap() + 1,
            width = db::latest_migration_version().len()
        );
        c.execute(
            "INSERT INTO schema_migrations VALUES(?1,'now')",
            [&newer_version],
        )
        .unwrap();
        drop(c);
        assert!(validate_backup(&newer).unwrap_err().contains("lebih baru"));
    }
    #[test]
    fn restore_name_rejects_paths_and_rotation_keeps_fourteen() {
        assert!(validate_name("../x").is_err());
        assert!(validate_name("sub\\x.db").is_err());
        assert!(validate_name("file.db").is_ok());
        assert!(validate_name("C:drive.db").is_err());
        let dir = tempfile::tempdir().unwrap();
        for i in 0..15 {
            fs::write(dir.path().join(format!("auto-{i}.db")), b"x").unwrap();
        }
        for i in 0..6 {
            fs::write(
                dir.path().join(format!("safety-before-import-{i}.db")),
                b"x",
            )
            .unwrap();
        }
        rotate(dir.path(), 14).unwrap();
        let count_with_prefix = |prefix: &str| {
            fs::read_dir(dir.path())
                .unwrap()
                .filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
                .count()
        };
        assert_eq!(count_with_prefix("auto-"), 14);
        assert_eq!(count_with_prefix("safety-before-import-"), 6);
        rotate_safety(dir.path(), 5).unwrap();
        assert_eq!(count_with_prefix("auto-"), 14);
        assert_eq!(count_with_prefix("safety-before-import-"), 5);
        fs::write(dir.path().join("auto-extra.db"), b"x").unwrap();
        rotate(dir.path(), 14).unwrap();
        assert_eq!(count_with_prefix("auto-"), 14);
        assert_eq!(count_with_prefix("safety-before-import-"), 5);
    }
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
