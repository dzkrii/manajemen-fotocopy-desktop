use crate::host::DesktopHost;
use fotocopy_core::{
    Host, backup, db, google, impor, modal, reports, services, settings, stock, transactions,
    updater,
};
use rusqlite::Connection;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// Versi aplikasi saat ini (dibaca saat compile dari `crates/app/Cargo.toml`).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn updater_error(detail: String) -> UiError {
    let lower = detail.to_lowercase();
    if [
        "timeout",
        "timed out",
        "error sending request",
        "dns",
        "connection",
        "tls",
    ]
    .iter()
    .any(|pattern| lower.contains(pattern))
    {
        UiError {
            message: "Tidak dapat terhubung ke server pembaruan. Periksa koneksi internet Anda."
                .to_string(),
            retryable: true,
            detail: Some(detail),
        }
    } else {
        UiError {
            message: detail.clone(),
            retryable: false,
            detail: Some(detail),
        }
    }
}

#[derive(Debug, Clone)]
pub struct UiError {
    pub message: String,
    pub retryable: bool,
    pub detail: Option<String>,
}
impl From<String> for UiError {
    fn from(detail: String) -> Self {
        let lower = detail.to_lowercase();
        let (message, retryable) =
            if lower.contains("invalid_grant") || lower.contains("unauthorized") {
                (
                    "Sesi Google berakhir atau akses ditolak. Silakan masuk ulang.",
                    false,
                )
            } else if lower.contains("database is locked") || lower.contains("database is busy") {
                ("Database sedang digunakan. Silakan coba lagi.", true)
            } else if lower.contains("disk i/o error") {
                (
                    "Terjadi kesalahan saat membaca atau menulis penyimpanan.",
                    false,
                )
            } else if lower.contains("no such table") {
                (
                    "Struktur database tidak lengkap. Periksa atau pulihkan database Anda.",
                    false,
                )
            } else if lower.contains("unique constraint failed") {
                ("Data sudah ada. Gunakan nilai yang berbeda.", false)
            } else if lower.contains("foreign key constraint failed") {
                ("Data terkait tidak ditemukan atau masih digunakan.", false)
            } else if lower.contains("readonly database") || lower.contains("read-only database") {
                ("Database hanya dapat dibaca. Periksa izin aksesnya.", false)
            } else if lower.contains("file is not a database") {
                ("Berkas yang dipilih bukan database yang valid.", false)
            } else if [
                "timeout",
                "timed out",
                "error sending request",
                "dns",
                "connection",
                "tls",
            ]
            .iter()
            .any(|pattern| lower.contains(pattern))
            {
                (
                    "Tidak dapat terhubung ke Google. Periksa koneksi internet Anda.",
                    true,
                )
            } else {
                (detail.as_str(), false)
            };
        Self {
            message: message.to_owned(),
            retryable,
            detail: Some(detail),
        }
    }
}
impl std::fmt::Display for UiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for UiError {}
type Result<T> = std::result::Result<T, UiError>;

pub struct Backend {
    dir: PathBuf,
    db: Mutex<Connection>,
}
impl Backend {
    pub fn open(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir)
            .map_err(|e| UiError::from(format!("Gagal membuat folder data: {e}")))?;
        let conn = Connection::open(dir.join("fotocopy.db"))
            .map_err(|e| UiError::from(format!("Gagal membuka database: {e}")))?;
        db::initialize(&conn)
            .map_err(|e| UiError::from(format!("Gagal menyiapkan database: {e}")))?;
        Ok(Self {
            dir,
            db: Mutex::new(conn),
        })
    }
    pub fn open_default() -> Result<Self> {
        Self::open(
            DesktopHost
                .data_dir()
                .map_err(|e| UiError::from(format!("Gagal menemukan folder data: {e}")))?,
        )
    }
    fn with_db<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> std::result::Result<T, String>,
    ) -> Result<T> {
        let mut c = self.db.lock().map_err(|_| UiError {
            message: "Database tidak tersedia".into(),
            retryable: false,
            detail: None,
        })?;
        f(&mut c).map_err(UiError::from)
    }
    pub fn services_list(&self, inactive: bool) -> Result<Vec<services::Service>> {
        self.with_db(|c| services::services_list_db(c, inactive))
    }
    pub fn service_save(&self, input: services::ServiceInput) -> Result<services::Service> {
        self.with_db(|c| services::service_save_db(c, input))
    }
    pub fn service_delete(&self, id: String) -> Result<()> {
        self.with_db(|c| services::service_delete_db(c, id))
    }
    pub fn stock_list(&self) -> Result<Vec<stock::StockItem>> {
        self.with_db(|c| stock::stock_list_db(c))
    }
    pub fn stock_batches(&self, item: &str) -> Result<Vec<modal::StockBatch>> {
        self.with_db(|c| modal::stock_batches_db(c, item))
    }
    pub fn stock_save(&self, input: stock::StockItemInput) -> Result<stock::StockItem> {
        self.with_db(|c| stock::stock_save_db(c, input))
    }
    /// Menyimpan template import kosong ke `path`.
    pub fn impor_template(&self, path: &Path) -> Result<()> {
        let isi = impor::template()?;
        std::fs::write(path, isi).map_err(|e| {
            UiError::from(format!(
                "Berkas tidak bisa ditulis. Tutup dulu bila sedang terbuka di Excel, atau pilih folder lain. ({e})"
            ))
        })
    }
    /// Membaca berkas Excel dan memeriksanya terhadap data yang ada, tanpa menyimpan.
    pub fn impor_periksa(&self, path: &Path) -> Result<(impor::Berkas, impor::Ringkasan)> {
        let bytes = std::fs::read(path).map_err(|e| {
            UiError::from(format!(
                "Berkas tidak bisa dibuka. Pastikan berkasnya masih ada, lalu coba lagi. ({e})"
            ))
        })?;
        let berkas = impor::baca(&bytes)?;
        let ringkasan = self.with_db(|c| impor::periksa(c, &berkas))?;
        Ok((berkas, ringkasan))
    }
    /// Membuat cadangan pengaman, lalu menyimpan seluruh isi berkas sekaligus.
    pub fn impor_terapkan(&self, berkas: &impor::Berkas) -> Result<impor::Ringkasan> {
        self.backup_create()?;
        self.with_db(|c| impor::terapkan(c, berkas))
    }
    pub fn stock_delete(&self, id: String) -> Result<()> {
        self.with_db(|c| stock::stock_delete_db(id, c))
    }
    pub fn stock_move(&self, input: stock::MoveInput) -> Result<stock::StockItem> {
        self.with_db(|c| stock::stock_move_db(input, c))
    }
    pub fn stock_movements_list(
        &self,
        id: Option<String>,
        limit: Option<i64>,
    ) -> Result<Vec<stock::StockMovement>> {
        self.with_db(|c| stock::stock_movements_list_db(id, limit, c))
    }
    pub fn transaction_create(
        &self,
        input: transactions::CreateInput,
    ) -> Result<transactions::Transaction> {
        self.with_db(|c| transactions::transaction_create_db(c, input))
    }
    pub fn transaction_get(&self, id: &str) -> Result<transactions::Transaction> {
        self.with_db(|c| transactions::get(c, id, true))
    }
    pub fn transactions_list(
        &self,
        filter: transactions::Filter,
    ) -> Result<Vec<transactions::Transaction>> {
        self.with_db(|c| transactions::transactions_list_db(c, filter))
    }
    pub fn transaction_void(
        &self,
        id: String,
        reason: Option<String>,
    ) -> Result<transactions::Transaction> {
        self.with_db(|c| transactions::transaction_void_db(c, id, reason))
    }
    pub fn report_daily(&self, date: &str) -> Result<reports::DailyReport> {
        self.with_db(|c| reports::report_daily_db(c, date))
    }
    pub fn report_range(&self, from: &str, to: &str) -> Result<reports::RangeReport> {
        self.with_db(|c| reports::report_range_db(c, from, to))
    }
    pub fn settings_get(&self) -> Result<settings::Settings> {
        self.with_db(|c| settings::settings_get_db(c))
    }
    pub fn settings_save(&self, input: settings::SettingsInput) -> Result<settings::Settings> {
        self.with_db(|c| settings::settings_save_db(c, input))
    }
    pub fn backup_export(&self, path: &Path) -> Result<backup::BackupInfo> {
        backup::export(&self.db, path).map_err(Into::into)
    }
    pub fn backup_import(&self, path: &Path) -> Result<backup::BackupInfo> {
        let dir = backup::backups_dir(&self.dir).map_err(UiError::from)?;
        backup::install_import_at(&self.db, path, &self.dir.join("fotocopy.db"), &dir)
            .map_err(Into::into)
    }
    pub fn backup_list(&self) -> Result<Vec<backup::BackupFile>> {
        backup::backup_auto_list(&self.dir).map_err(Into::into)
    }
    pub fn backup_create(&self) -> Result<backup::BackupFile> {
        backup::create_auto(&self.dir, &self.db).map_err(Into::into)
    }
    pub fn startup(&self) -> Result<()> {
        if backup::auto_backup_due(&self.dir) {
            self.backup_create()?;
        }
        google::auto_backup_if_due(&self.dir, &self.db).map_err(Into::into)
    }
    pub fn google_status(&self) -> Result<google::GoogleStatus> {
        google::google_status(&self.dir).map_err(Into::into)
    }
    pub fn google_sign_in(&self) -> Result<google::GoogleStatus> {
        google::google_sign_in(&self.dir, |url| {
            DesktopHost.open_url(url).map_err(|e| e.to_string())
        })
        .map_err(Into::into)
    }
    pub fn google_sign_out(&self) -> Result<google::GoogleStatus> {
        google::google_sign_out(&self.dir).map_err(Into::into)
    }
    pub fn google_set_auto_backup(&self, enabled: bool) -> Result<google::GoogleStatus> {
        google::google_set_auto_backup(&self.dir, enabled).map_err(Into::into)
    }
    pub fn cloud_backup_now(&self) -> Result<google::CloudBackup> {
        google::cloud_backup_now(&self.dir, &self.db).map_err(Into::into)
    }
    pub fn cloud_backup_list(&self) -> Result<Vec<google::CloudBackup>> {
        google::cloud_backup_list(&self.dir).map_err(Into::into)
    }
    pub fn cloud_backup_delete(&self, id: &str) -> Result<()> {
        google::cloud_backup_delete(&self.dir, id).map_err(Into::into)
    }
    pub fn cloud_backup_restore(&self, id: &str) -> Result<backup::BackupInfo> {
        google::cloud_backup_restore(&self.dir, &self.db, id).map_err(Into::into)
    }
    /// Memeriksa ketersediaan pembaruan dari manifest GitHub Releases. Blocking; panggil di thread latar.
    pub fn update_check(
        &self,
        config: &updater::UpdateConfig,
    ) -> Result<updater::UpdateCheckResult> {
        updater::check_for_updates(APP_VERSION, config).map_err(updater_error)
    }
    /// Mengunduh, memverifikasi SHA-256 + Ed25519, membuat cadangan DB pengaman, lalu mengganti biner aplikasi.
    /// Blocking; panggil di thread latar.
    pub fn update_download_and_install(
        &self,
        update: &updater::AvailableUpdate,
        config: &updater::UpdateConfig,
        on_progress: impl FnMut(updater::DownloadProgress),
    ) -> Result<()> {
        let staging = self.dir.join("updates");
        let verified = updater::download_and_verify(update, &staging, config, on_progress)
            .map_err(updater_error)?;
        // Pastikan database lokal memiliki cadangan pengaman sebelum mengganti biner aplikasi.
        if let Err(err) = backup::create_auto(&self.dir, &self.db) {
            let _ = std::fs::remove_file(&verified);
            return Err(UiError::from(format!(
                "Gagal membuat cadangan pengaman sebelum pembaruan: {err}"
            )));
        }
        updater::apply_verified_update(&verified).map_err(updater_error)?;
        Ok(())
    }
    /// Menjalankan ulang executable aplikasi yang telah diperbarui.
    pub fn update_relaunch(&self) -> Result<()> {
        updater::relaunch_current_exe().map_err(updater_error)
    }
}

/// Menjalankan pekerjaan blocking dan mengirim hasil ke event loop Rune.
pub fn run_background<S: 'static, T: Send + 'static>(
    handle: rune::AppHandle<S>,
    backend: Arc<Backend>,
    job: impl FnOnce(&Backend) -> Result<T> + Send + 'static,
    apply: impl FnOnce(&mut S, &mut rune::Tx, Result<T>) -> bool + Send + 'static,
) -> std::io::Result<()> {
    rune::task::spawn("fotocopy-backend", move || {
        let result = job(&backend);
        handle.update_if(move |state, tx| apply(state, tx, result));
    })
}

#[cfg(test)]
mod error_tests {
    use super::UiError;

    #[test]
    fn mengenali_kesalahan_database_dan_jaringan() {
        let cases = [
            (
                "database is locked",
                "Database sedang digunakan. Silakan coba lagi.",
                true,
            ),
            (
                "database is busy",
                "Database sedang digunakan. Silakan coba lagi.",
                true,
            ),
            (
                "disk I/O error",
                "Terjadi kesalahan saat membaca atau menulis penyimpanan.",
                false,
            ),
            (
                "no such table: services",
                "Struktur database tidak lengkap. Periksa atau pulihkan database Anda.",
                false,
            ),
            (
                "UNIQUE constraint failed: services.name",
                "Data sudah ada. Gunakan nilai yang berbeda.",
                false,
            ),
            (
                "FOREIGN KEY constraint failed",
                "Data terkait tidak ditemukan atau masih digunakan.",
                false,
            ),
            (
                "attempt to write a readonly database",
                "Database hanya dapat dibaca. Periksa izin aksesnya.",
                false,
            ),
            (
                "file is not a database",
                "Berkas yang dipilih bukan database yang valid.",
                false,
            ),
            (
                "timeout",
                "Tidak dapat terhubung ke Google. Periksa koneksi internet Anda.",
                true,
            ),
            (
                "error sending request",
                "Tidak dapat terhubung ke Google. Periksa koneksi internet Anda.",
                true,
            ),
            (
                "DNS failure",
                "Tidak dapat terhubung ke Google. Periksa koneksi internet Anda.",
                true,
            ),
            (
                "connection refused",
                "Tidak dapat terhubung ke Google. Periksa koneksi internet Anda.",
                true,
            ),
            (
                "TLS error",
                "Tidak dapat terhubung ke Google. Periksa koneksi internet Anda.",
                true,
            ),
            (
                "invalid_grant",
                "Sesi Google berakhir atau akses ditolak. Silakan masuk ulang.",
                false,
            ),
            (
                "HTTP 401 connection unauthorized",
                "Sesi Google berakhir atau akses ditolak. Silakan masuk ulang.",
                false,
            ),
            (
                "unauthorized",
                "Sesi Google berakhir atau akses ditolak. Silakan masuk ulang.",
                false,
            ),
            ("Stok tidak cukup", "Stok tidak cukup", false),
            // Regresi: angka/nama berkas yang memuat "401" tidak boleh dianggap error otorisasi.
            (
                "Stok tidak cukup, tersisa 401 lembar",
                "Stok tidak cukup, tersisa 401 lembar",
                false,
            ),
            (
                "gagal menyimpan safety-before-import-20261217T140100.db",
                "gagal menyimpan safety-before-import-20261217T140100.db",
                false,
            ),
            (
                "Format tanggal harus YYYY-MM-DD",
                "Format tanggal harus YYYY-MM-DD",
                false,
            ),
        ];
        for (input, expected, retryable) in cases {
            let error = UiError::from(input.to_owned());
            assert_eq!(error.message, expected, "{input}");
            assert_eq!(error.retryable, retryable, "{input}");
            assert_eq!(error.detail.as_deref(), Some(input));
        }
    }
}
