use fotocopy_core::{CoreError, Host};
use std::{io, path::PathBuf};

/// Integrasi desktop dengan lokasi data yang kompatibel dengan Tauri.
pub struct DesktopHost;

impl Host for DesktopHost {
    fn data_dir(&self) -> Result<PathBuf, CoreError> {
        dirs::config_dir()
            .map(|p| p.join("id.fotocopy.manajemen"))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Folder data aplikasi tidak tersedia",
                )
                .into()
            })
    }
    fn open_url(&self, url: &str) -> Result<(), CoreError> {
        open::that(url).map_err(CoreError::Io)
    }
    fn pick_save_path(&self, suggested_name: &str) -> Result<Option<PathBuf>, CoreError> {
        Ok(rfd::FileDialog::new()
            .set_file_name(suggested_name)
            .save_file())
    }
}
