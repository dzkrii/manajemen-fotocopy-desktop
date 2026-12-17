//! Domain core for the Fotocopy application.
//!
//! This initial extraction establishes the storage boundary. Blocking operations
//! such as OAuth and backup transfer should be called from a background thread.

use rusqlite::Connection;
use std::{path::PathBuf, sync::Mutex};

pub mod db;
pub mod backup;
pub mod google;
pub mod services;
pub mod stock;
pub mod transactions;
pub mod reports;
pub mod settings;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct App {
    pub(crate) db: Mutex<Connection>,
    pub(crate) data_dir: PathBuf,
}

impl App {
    pub fn open(data_dir: impl Into<PathBuf>) -> Result<Self, CoreError> {
        let data_dir = data_dir.into();
        std::fs::create_dir_all(&data_dir)?;
        let db = Connection::open(data_dir.join("fotocopy.db"))?;
        db::initialize(&db).map_err(|e| CoreError::Database(rusqlite::Error::InvalidParameterName(e.to_string())))?;
        Ok(Self { db: Mutex::new(db), data_dir })
    }
}

/// Host integration points for features owned by the desktop shell.
pub trait Host {
    fn data_dir(&self) -> Result<PathBuf, CoreError>;
    fn open_url(&self, url: &str) -> Result<(), CoreError>;
    fn pick_save_path(&self, suggested_name: &str) -> Result<Option<PathBuf>, CoreError>;
}

#[cfg(test)]
mod tests;
