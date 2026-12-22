//! Konteks aplikasi bersama untuk menjalankan pekerjaan latar backend dari handler UI.
//!
//! Seluruh halaman (`kasir`, `riwayat`, `layanan`, `stok`, `laporan`, `pengaturan`) memakai
//! [`run_job`] agar pengambilan [`Backend`] + [`AppHandle`], penjagaan hasil usang (*sequence
//! guard* per kunci), dan pemetaan [`UiError`] ke [`ToastQueue`](crate::widgets::ToastQueue) /
//! [`ErrorBanner`] berlangsung seragam.

use std::collections::HashMap;
use std::sync::Arc;

use rune::{AppHandle, Tx};

use crate::AppState;
use crate::backend::{self, Backend, UiError};
use crate::widgets::ErrorBanner;

/// Pelacak nomor urut pekerjaan latar per kunci untuk membuang hasil usang (*stale response*).
///
/// Disimpan di [`AppState`] sehingga halaman tidak perlu mengelola penghitung `seq` manual
/// untuk setiap operasi.
#[derive(Debug, Default)]
pub struct JobTracker {
    seqs: HashMap<&'static str, u64>,
}

impl JobTracker {
    /// Menaikkan nomor urut untuk kunci `key` dan mengembalikan nomor urut terbaru.
    pub fn next(&mut self, key: &'static str) -> u64 {
        let entry = self.seqs.entry(key).or_insert(0);
        *entry = entry.wrapping_add(1);
        *entry
    }

    /// Mengembalikan `true` hanya jika `seq` masih merupakan permintaan terbaru untuk `key`.
    pub fn is_current(&self, key: &'static str, seq: u64) -> bool {
        self.seqs.get(key).copied() == Some(seq)
    }
}

/// Menjalankan operasi blocking [`Backend`] di thread pekerja via [`backend::run_background`]
/// dengan penjagaan hasil usang per kunci.
///
/// Mengembalikan `true` jika pekerjaan berhasil dijadwalkan ke thread pekerja, atau `false` bila
/// `s.backend` / `s.app_handle` belum tersedia (misalnya pada test widget headless tanpa database)
/// atau gagal membuat thread pekerja.
///
/// Setiap pemanggilan dengan `key` yang sama otomatis membatalkan penerapan hasil dari pemanggilan
/// sebelumnya: bila pekerjaan lama selesai belakangan, closure `apply` tidak akan dijalankan dan
/// `update_if` mengembalikan `false`.
///
/// # Contoh lengkap
///
/// ```no_run
/// use fotocopy_app::{AppState, app_ctx};
/// use fotocopy_app::backend::UiError;
/// use fotocopy_core::settings::Settings;
///
/// fn muat_nama_toko(s: &mut AppState) {
///     let started = app_ctx::run_job(
///         s,
///         "contoh.settings_get",
///         |b| b.settings_get(),
///         |s, tx, res: Result<Settings, UiError>| match res {
///             Ok(settings) => {
///                 s.store_name = settings.store_name;
///                 true
///             }
///             Err(err) => {
///                 app_ctx::toast_error(s, tx, "Gagal memuat pengaturan", &err);
///                 true
///             }
///         },
///     );
///     let _ = started;
/// }
/// ```
pub fn run_job<T: Send + 'static>(
    s: &mut AppState,
    key: &'static str,
    job: impl FnOnce(&Backend) -> Result<T, UiError> + Send + 'static,
    apply: impl FnOnce(&mut AppState, &mut Tx, Result<T, UiError>) -> bool + Send + 'static,
) -> bool {
    let seq = s.jobs.next(key);
    let (Some(backend), Some(handle)) = (s.backend.clone(), s.app_handle.clone()) else {
        return false;
    };

    if let Err(err) = backend::run_background(handle, backend, job, move |state, tx, res| {
        if !state.jobs.is_current(key, seq) {
            return false;
        }
        apply(state, tx, res)
    }) {
        eprintln!("Gagal menjadwalkan pekerjaan latar '{key}': {err}");
        return false;
    }

    true
}

/// Memetakan [`UiError`] menjadi toast galat persisten pada [`AppState::toasts`].
pub fn toast_error(s: &mut AppState, tx: &mut Tx, title: impl Into<String>, err: &UiError) {
    s.toasts.error(title, Some(err.message.clone()), tx);
}

/// Memetakan [`UiError`] menjadi [`ErrorBanner`] dengan pesan ramah pengguna dalam Bahasa Indonesia.
pub fn error_banner(
    key: impl Into<String>,
    title: impl Into<String>,
    err: &UiError,
) -> ErrorBanner {
    ErrorBanner::new(&err.message).key(key).title(title)
}

/// Menjalankan `Backend::startup()` di thread latar untuk cadangan harian otomatis (lokal dan
/// Google Drive bila aktif) serta menyegarkan nama toko di sidebar.
pub fn run_startup(s: &mut AppState) {
    if s.backend.is_none() || s.app_handle.is_none() {
        return;
    }

    // `BACKUP_LOCK` di core bersifat global per proses (aman di produksi: satu database). Di unit
    // test banyak aplikasi headless berjalan paralel, sehingga cadangan otomatis saat startup akan
    // berebut kunci dengan test cadangan lain dan membuatnya gagal acak. Logika `startup()` diuji
    // terpisah di `tests/backend_startup.rs` (proses sendiri).
    if !cfg!(test) {
        let _ = run_job(
            s,
            "app.startup",
            |b| b.startup(),
            |s, tx, res| match res {
                Ok(()) => false,
                Err(err) => {
                    toast_error(s, tx, "Cadangan otomatis startup gagal", &err);
                    true
                }
            },
        );
        crate::update_ui::check_updates(s, true);
    }

    let _ = run_job(
        s,
        "app.initial_settings",
        |b| b.settings_get(),
        |s, _tx, res| match res {
            Ok(settings) => {
                s.store_name = settings.store_name;
                s.store_address = settings.store_address;
                s.store_phone = settings.store_phone;
                true
            }
            Err(_) => false,
        },
    );
}

/// Helper untuk memaksa penjadwalan pekerjaan pada `Backend` dan `AppHandle` eksplisit
/// (berguna saat menyegarkan ulang database setelah gagal membuka di awal).
pub fn open_default_backend_async(handle: AppHandle<AppState>) {
    let _ = rune::task::spawn("fotocopy-open-db", move || {
        let res = Backend::open_default().map(Arc::new);
        handle.update_if(move |s, _tx| {
            match res {
                Ok(backend) => {
                    s.backend = Some(backend);
                    s.db_error = None;
                    run_startup(s);
                    if s.screen == crate::Screen::Page {
                        crate::pages::on_enter_page(s, s.active_page);
                    }
                }
                Err(err) => {
                    s.db_error = Some(err);
                }
            }
            true
        });
    });
}
