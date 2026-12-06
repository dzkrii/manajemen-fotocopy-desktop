use crate::{AppDb, db};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub store_name: String,
    pub store_address: String,
    pub store_phone: String,
}
pub type SettingsInput = Settings;

#[tauri::command]
pub fn settings_get(state: State<'_, AppDb>) -> Result<Settings, String> {
    let c = db::conn(&state)?;
    settings_get_db(&c)
}
#[tauri::command]
pub fn settings_save(input: SettingsInput, state: State<'_, AppDb>) -> Result<Settings, String> {
    let c = db::conn(&state)?;
    settings_save_db(&c, input)
}
pub fn settings_get_db(c: &Connection) -> Result<Settings, String> {
    c.query_row("SELECT store_name,store_address,store_phone FROM settings WHERE id='main' AND deleted_at IS NULL", [], |r| Ok(Settings { store_name:r.get(0)?, store_address:r.get(1)?, store_phone:r.get(2)? })).map_err(|e|e.to_string())
}
pub fn settings_save_db(c: &Connection, input: SettingsInput) -> Result<Settings, String> {
    if input.store_name.trim().is_empty() {
        return Err("Nama toko wajib diisi".into());
    }
    c.execute("UPDATE settings SET store_name=?1,store_address=?2,store_phone=?3,updated_at=?4 WHERE id='main'", rusqlite::params![input.store_name.trim(),input.store_address,input.store_phone,db::now()]).map_err(|e|e.to_string())?;
    settings_get_db(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn get_save_and_validate_name() {
        let c = Connection::open_in_memory().unwrap();
        crate::db::initialize(&c).unwrap();
        assert_eq!(settings_get_db(&c).unwrap().store_name, "Toko Fotocopy");
        let s = settings_save_db(
            &c,
            Settings {
                store_name: "Toko Baru".into(),
                store_address: "Jl".into(),
                store_phone: "1".into(),
            },
        )
        .unwrap();
        assert_eq!(s.store_name, "Toko Baru");
        assert!(
            settings_save_db(
                &c,
                Settings {
                    store_name: "  ".into(),
                    store_address: "".into(),
                    store_phone: "".into()
                }
            )
            .is_err()
        );
    }
}
