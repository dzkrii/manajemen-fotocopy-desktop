//! Domain core for the Fotocopy application.
//!
//! This initial extraction establishes the storage boundary. Blocking operations
//! such as OAuth and backup transfer should be called from a background thread.

use std::path::PathBuf;

pub mod db;
pub mod backup;
pub mod google;
pub mod impor;
pub mod modal;
pub mod services;
pub mod stock;
pub mod transactions;
pub mod reports;
pub mod settings;
pub mod updater;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
}

/// Host integration points for features owned by the desktop shell.
pub trait Host {
    fn data_dir(&self) -> Result<PathBuf, CoreError>;
    fn open_url(&self, url: &str) -> Result<(), CoreError>;
    fn pick_save_path(&self, suggested_name: &str) -> Result<Option<PathBuf>, CoreError>;
}

#[cfg(test)]
mod tests;
