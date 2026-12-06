use chrono::{Local, Offset, TimeZone, Utc};
use rusqlite::Connection;
use uuid::Uuid;

const MIGRATIONS: &[(&str, &str)] = &[
    ("0001", include_str!("../migrations/0001_initial.sql")),
    ("0002", include_str!("../migrations/0002_settings.sql")),
];

pub fn latest_migration_version() -> &'static str {
    MIGRATIONS.last().expect("at least one migration").0
}

pub fn now() -> String {
    Utc::now().to_rfc3339()
}
pub fn local_date() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}
pub fn local_date_at(value: chrono::DateTime<Utc>, offset: chrono::FixedOffset) -> String {
    value.with_timezone(&offset).format("%Y-%m-%d").to_string()
}
pub fn local_date_for(value: chrono::DateTime<Utc>) -> String {
    let offset = value.with_timezone(&Local).offset().fix();
    local_date_at(value, offset)
}
pub fn local_day_bounds(date: &str) -> Result<(String, String), String> {
    let parsed = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| "Format tanggal harus YYYY-MM-DD".to_string())?;
    let local_midnight = parsed.and_hms_opt(0, 0, 0).expect("midnight valid");
    let offset = Local
        .from_local_datetime(&local_midnight)
        .earliest()
        .ok_or_else(|| "Zona waktu lokal tidak valid untuk tanggal ini".to_string())?
        .offset()
        .fix();
    local_day_bounds_at(date, offset)
}
pub fn local_day_bounds_at(
    date: &str,
    offset: chrono::FixedOffset,
) -> Result<(String, String), String> {
    let parsed = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| "Format tanggal harus YYYY-MM-DD".to_string())?;
    let start = parsed
        .and_hms_opt(0, 0, 0)
        .expect("midnight valid")
        .and_local_timezone(offset)
        .single()
        .expect("fixed offset")
        .with_timezone(&Utc);
    let end = (parsed.succ_opt().ok_or("Tanggal tidak valid")?)
        .and_hms_opt(0, 0, 0)
        .expect("midnight valid")
        .and_local_timezone(offset)
        .single()
        .expect("fixed offset")
        .with_timezone(&Utc);
    Ok((start.to_rfc3339(), end.to_rfc3339()))
}
pub fn id() -> String {
    Uuid::new_v4().to_string()
}
pub fn initialize(c: &Connection) -> Result<(), Error> {
    c.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS schema_migrations(version TEXT PRIMARY KEY, applied_at TEXT NOT NULL);")?;
    for (version, migration) in MIGRATIONS {
        let applied: bool = c.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=?1)",
            [version],
            |r| r.get(0),
        )?;
        if applied {
            continue;
        }
        let tx = c.unchecked_transaction()?;
        tx.execute_batch(migration)?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES(?1, ?2)",
            rusqlite::params![version, now()],
        )?;
        tx.commit()?;
    }
    Ok(())
}
pub fn seed(c: &Connection) -> Result<(), Error> {
    let n: i64 = c.query_row("SELECT count(*) FROM services", [], |r| r.get(0))?;
    if n != 0 {
        return Ok(());
    }
    let tx = c.unchecked_transaction()?;
    let stamp = now();
    for (name, cat, unit, price) in [
        ("Fotocopy A4 BW", "fotocopy", "lembar", 300),
        ("Print warna", "print", "lembar", 1500),
        ("Jilid", "jilid", "jilid", 5000),
    ] {
        tx.execute("INSERT INTO services(id,name,category,unit,price,active,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,1,?6,?6)", rusqlite::params![id(),name,cat,unit,price,stamp])?;
    }
    let service: String = tx.query_row(
        "SELECT id FROM services WHERE name='Fotocopy A4 BW'",
        [],
        |r| r.get(0),
    )?;
    tx.execute("INSERT INTO service_price_tiers(id,service_id,min_qty,price,created_at,updated_at) VALUES(?1,?2,100,250,?3,?3)", rusqlite::params![id(),service,stamp])?;
    tx.execute("INSERT INTO stock_items(id,name,unit,qty,min_qty,created_at,updated_at) VALUES(?1,'Kertas A4','rim',10,2,?2,?2)", rusqlite::params![id(),stamp])?;
    tx.commit()?;
    Ok(())
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self(e.to_string())
    }
}
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Error(pub String);
impl From<Error> for String {
    fn from(e: Error) -> Self {
        e.0
    }
}
pub fn conn<'a>(state: &'a crate::AppDb) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
    state
        .0
        .lock()
        .map_err(|_| "Database sedang sibuk".to_string())
}
