# Panduan Menulis Halaman Rune (`fotocopy-app`)

Dokumen ini menjadi acuan bagi worker halaman agar setiap halaman pada `crates/app/src/pages/` memakai pola state, `view(...)`, widget bersama, dan pekerjaan latar yang seragam tanpa perlu mengubah `crates/app/src/lib.rs`.

## 1. Struktur Modul & Tanda Tangan `view`

Setiap halaman berada pada file tersendiri di `crates/app/src/pages/<halaman>.rs` (`kasir.rs`, `riwayat.rs`, `layanan.rs`, `stok.rs`, `laporan.rs`, `pengaturan.rs`) dan didaftarkan di `crates/app/src/pages/mod.rs`.

Setiap modul halaman **wajib** mengekspor:
1. Sub-state `<Halaman>State` dengan `#[derive(Default)]`.
2. Fungsi `view` dengan tanda tangan seragam:

```rust
pub fn view(
    s: &AppState,
    cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El
```

3. Fungsi `handle_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool` untuk menangani pintasan keyboard yang tidak dikonsumsi oleh kontrol terfokus.

`AppState` di `crates/app/src/lib.rs` hanya memegang satu field per halaman (mis. `pub kasir: KasirState`). Menambah field di `KasirState` tidak mengubah `lib.rs`.

## 2. Pola State Halaman

- Simpan seluruh state tampilan, filter, input (`rune::TextEdit`), halaman aktif paginasi (`usize`), dan flag modal (`bool`) di `<Halaman>State`.
- Jangan menulis logika bisnis atau kueri SQLite langsung di dalam `view(...)`; `view` harus murni membaca `&AppState`.
- Mutasi state dilakukan di handler UI (`.on_press(|s: &mut AppState, tx: &mut Tx| { ... })`). Gunakan `tx.instant()` untuk perpindahan halaman atau perubahan yang tidak perlu animasi spring.

## 3. Memakai Widget Bersama (`crate::widgets`)

Seluruh widget bersama berada di `crates/app/src/widgets/`:

- **`Modal`** (`widgets::modal::Modal`):
  ```rust
  Modal::new("layanan-form", "Tambah Layanan")
      .open(s.layanan.modal_terbuka)
      .width(560.0)
      .child(form_body)
      .footer(footer_buttons)
      .on_close(|s: &mut AppState| s.layanan.modal_terbuka = false)
      .build(k, overlays);
  ```
- **`ConfirmDialog`** (`widgets::confirm_dialog::ConfirmDialog`):
  - Mendukung mode destruktif (`.danger(true)`), status sibuk (`.busy(bool)`), serta input alasan opsional (`.with_reason(&s.riwayat.alasan, |s: &mut AppState| &mut s.riwayat.alasan)`).
  - Merender overlay ke `overlays`.
- **`ToastQueue`** (`s.toasts` di `AppState`, `widgets::toast`):
  - Panggil dari handler:
    - `s.toasts.success("Judul", Some("Detail".into()), tx);` (hilang otomatis 6 detik)
    - `s.toasts.info("Judul", None, tx);` (hilang otomatis 6 detik)
    - `s.toasts.error("Gagal", Some(err.to_string()), tx);` (persisten sampai ditutup pengguna)
  - `ToastRegion` sudah di-mount secara global di `lib.rs`; halaman tidak perlu me-mount ulang.
- **`Pager`** (`widgets::pager::{Pager, PagerMetrics}`):
  - Hitung potongan slice data dengan `let m = PagerMetrics::compute(page, items.len(), 20); let visible = m.slice(&items);`.
  - Render di bawah kartu tabel dengan `.children(Pager::new("riwayat-pager", m.page, items.len(), 20, "transaksi").on_page(|s: &mut AppState, p, _| s.riwayat.page = p).build(t, k))`. Otomatis tersembunyi jika hanya 1 halaman.
- **`EmptyState`** (`widgets::empty_state::EmptyState`):
  - Gunakan saat daftar/hasil filter kosong; mendukung ikon dari `crate::icons` dan tombol aksi opsional.
- **`ErrorBanner`** (`widgets::error_banner::{ErrorBanner, ErrorBannerVariant}`):
  - Gunakan `ErrorBannerVariant::Inline` untuk galat di atas konten atau `ErrorBannerVariant::Empty` saat seluruh area gagal dimuat, lengkap dengan `.on_retry(...)` (`"Coba lagi"`).

Untuk konsistensi tombol di luar `ConfirmDialog`, gunakan skin dari `crate::widgets::{primary_button_skin, secondary_button_skin, danger_button_skin}`.

## 4. Pintasan Keyboard

Pintasan global yang tertulis di footer sidebar (`/`, `F2`, `Ctrl+Enter`) diarahkan dari `pages::handle_key`:
- `/` (saat fokus tidak berada di input teks) atau `F2` berpindah ke `NavPage::Kasir` dan memanggil `kasir::on_shortcut_cari_layanan(s, tx)`.
- `Ctrl+Enter` pada `NavPage::Kasir` memanggil `kasir::on_shortcut_bayar_cepat(s, tx)`.

## 5. Memanggil Backend & Pekerjaan Latar

Seluruh operasi SQLite, dialog file (`Host::pick_save_path`), dan Google Drive bersifat *blocking I/O* sehingga **wajib** dijalankan di thread pekerja melalui helper tunggal [`app_ctx::run_job`](../crates/app/src/app_ctx.rs). Halaman **tidak boleh** memanggil `Backend` langsung dari `view(...)` atau membuat `rune::task::spawn` / `seq` manual.

### Tanda Tangan `app_ctx::run_job`

```rust
pub fn run_job<T: Send + 'static>(
    s: &mut AppState,
    key: &'static str,
    job: impl FnOnce(&Backend) -> Result<T, UiError> + Send + 'static,
    apply: impl FnOnce(&mut AppState, &mut Tx, Result<T, UiError>) -> bool + Send + 'static,
) -> bool
```

Yang ditangani otomatis oleh `run_job`:
1. **Pengambilan `Arc<Backend>` dan `AppHandle<AppState>`** dari `AppState` (mengembalikan `false` secara aman pada test widget headless tanpa database).
2. **Sequence guard per kunci (`JobTracker` di `AppState`)**: setiap pemanggilan dengan `key` yang sama (mis. `"pengaturan.settings_get"` atau `"riwayat.list"`) menaikkan nomor urut otomatis dan membuang hasil lama jika ada permintaan yang lebih baru.
3. **Pengiriman hasil ke UI via `backend::run_background` -> `AppHandle::update_if`**: closure `apply` selalu dipanggil di thread UI dengan `&mut AppState` dan `&mut Tx` untuk `Ok` maupun `Err` agar flag `loading`/`saving` selalu bisa dibersihkan.

### Pemetaan `UiError` & Hook Navigasi

- **Gagal memuat data halaman (`ErrorBanner`)**: simpan `Option<UiError>` di `<Halaman>State`, lalu render dengan `app_ctx::error_banner(key, judul, err).on_retry(|s: &mut AppState| ...).build(t, k)`.
- **Gagal aksi/mutasi (`ToastQueue`)**: panggil `app_ctx::toast_error(s, tx, "Judul gagal", &err)` di dalam `apply`.
- **Muat otomatis saat halaman dibuka (`on_enter`)**: ekspor `pub fn on_enter(s: &mut AppState)` pada modul halaman dan daftarkan di `pages::on_enter_page` (`crates/app/src/pages/mod.rs`). Navigasi sidebar dan pintasan otomatis memanggilnya lewat `pages::navigate_to`.

### Contoh Lengkap (dari `crates/app/src/pages/pengaturan.rs`)

```rust
use fotocopy_core::settings::{Settings, SettingsInput};
use crate::{AppState, app_ctx};

pub fn on_enter(s: &mut AppState) {
    load_settings(s);
}

pub fn load_settings(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.pengaturan.loading_settings = true;
    s.pengaturan.settings_error = None;

    let started = app_ctx::run_job(
        s,
        "pengaturan.settings_get",
        |b| b.settings_get(),
        |s, _tx, res| {
            s.pengaturan.loading_settings = false;
            match res {
                Ok(settings) => {
                    s.store_name = settings.store_name.clone();
                    s.pengaturan.apply_loaded_settings(&settings);
                }
                Err(err) => {
                    s.pengaturan.settings_error = Some(err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.loading_settings = false;
    }
}

pub fn save_settings(s: &mut AppState, tx: &mut Tx) {
    if s.pengaturan.saving_settings {
        return;
    }
    let name = s.pengaturan.store_name.text.trim().to_string();
    if name.is_empty() {
        s.pengaturan.form_error = Some("Nama toko wajib diisi.".to_string());
        return;
    }

    s.pengaturan.form_error = None;
    s.pengaturan.saving_settings = true;
    let input = SettingsInput {
        store_name: name,
        store_address: s.pengaturan.store_address.text.trim().to_string(),
        store_phone: s.pengaturan.store_phone.text.trim().to_string(),
    };

    let started = app_ctx::run_job(
        s,
        "pengaturan.settings_save",
        move |b| b.settings_save(input),
        |s, tx, res| {
            s.pengaturan.saving_settings = false;
            match res {
                Ok(saved) => {
                    s.store_name = saved.store_name.clone();
                    s.pengaturan.apply_loaded_settings(&saved);
                    s.toasts
                        .success("Pengaturan toko disimpan", Some(saved.store_name), tx);
                }
                Err(err) => {
                    s.pengaturan.form_error = Some(err.message.clone());
                    app_ctx::toast_error(s, tx, "Gagal menyimpan pengaturan", &err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.saving_settings = false;
    }
}
```

### Pola Pengujian Headless dengan `Backend` Sementara

Gunakan `fotocopy_app::app_with_temp_backend(dir.path(), NavPage::<Halaman>)` dengan `headless_runtime` (klik navigasi) atau `headless_runtime_with_on_ready` (langsung memuat saat `on_ready`), lalu pompa `rt.frame(0.016)` sampai state selesai dimuat. Jangan menulis asersi yang bergantung pada zona waktu lokal mesin (CI berjalan di UTC).
