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

Operasi SQLite, ekspor berkas, dan sinkronisasi/unggah Google Drive bersifat *blocking I/O* sehingga tidak boleh dijalankan langsung di `view` atau memblokir event loop UI:

1. **Pekerjaan satu kali / proses bertahap (`rune::task::spawn` + `AppHandle::update_if`):**
   - Naikkan penghitung generasi di state (mis. `s.riwayat.load_seq += 1; let seq = s.riwayat.load_seq;`) dan set indikator memuat.
   - Jalankan pemanggilan ke modul `backend` di dalam `rune::task::spawn("nama-tugas", move || { ... })`.
   - Kirim hasil kembali ke UI melalui `handle.update_if(move |s: &mut AppState, tx: &mut Tx| { if s.riwayat.load_seq != seq { return false; } ... true })`. Kembalikan `true` hanya bila state terlihat berubah.
2. **Pencarian cepat / debounce (`rune::Latest<T>` + `AppSpec::poll`):**
   - Cocok untuk pencarian katalog layanan atau filter nota saat pengguna mengetik cepat agar hasil usang otomatis dibuang (*latest-wins*).
3. **Laporkan galat ke pengguna:**
   - Saat pekerjaan latar gagal, simpan pesan di `<Halaman>State` untuk ditampilkan lewat `ErrorBanner`, atau tampilkan `s.toasts.error(...)` agar kegagalan selalu terlihat jelas.
