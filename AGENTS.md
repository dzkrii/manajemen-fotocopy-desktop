# AGENTS.md — Panduan Agen Pengembang Manajemen Fotocopy

Dokumen ini berisi aturan wajib untuk setiap agen AI / kontributor yang bekerja pada repository **Manajemen Fotocopy Desktop**.

## 1. Arsitektur Ringkas

- **`crates/core`**: logika domain, SQLite (`rusqlite`), backup lokal & Google Drive, serta modul pembaruan aplikasi (`updater.rs`) dan CLI rilis (`release-tool`).
- **`crates/app`**: antarmuka desktop native berbasis **Rune** (`fotocopy-app`), menggunakan `#![forbid(unsafe_code)]`.
- **`src-tauri/` & `src/`**: aplikasi Tauri/SvelteKit warisan yang masih dijaga agar sinkron versinya.

## 2. Aturan Wajib Versioning (SemVer: `MAJOR.MINOR.PATCH`)

Aplikasi ini memiliki fitur **Check for Updates & In-App Self-Update** berbasis GitHub Releases (`latest.json`). Karena mekanisme update membandingkan versi menggunakan Semantic Versioning, **setiap perubahan yang membentuk pembaruan aplikasi WAJIB menaikkan versi agar tidak pernah kelupaan**.

### Versi Awal
- Rilis dasar dimulai dari **`0.1.0`**.

### Kapan & Bagaimana Menaikkan Versi
Setiap kali Anda menyelesaikan pekerjaan yang menambahkan fitur, memperbaiki bug, atau mengubah perilaku aplikasi yang akan dirilis ke pengguna, naikkan versi sebelum menyelesaikan tugas (kecuali jika pengguna secara eksplisit meminta mempertahankan versi saat ini atau perubahan hanya berupa dokumentasi internal/chore tanpa dampak rilis):

- **Naikkan `PATCH`** (`0.1.0` → `0.1.1`):
  - Perbaikan bug (*bug fix*), perbaikan UI/layout kecil, perbaikan teks, peningkatan performa/stabilitas, atau perbaikan tes/build yang memengaruhi biner rilis.
- **Naikkan `MINOR`** (`0.1.0` → `0.2.0`):
  - Penambahan fitur baru yang kompatibel ke belakang, halaman/modul baru, atau migrasi skema database baru yang kompatibel dengan data lama.
- **Naikkan `MAJOR`** (`0.x.y` → `1.0.0`, `1.x.y` → `2.0.0`):
  - Rilis produksi besar pertama (`1.0.0`) atau perubahan *breaking* (mis. format database/manifest tidak kompatibel mundur). Naikkan `MAJOR` hanya jika memang diminta atau disetujui pengguna.

### Daftar Berkas Versi yang Wajib Selalu Sinkron
Saat menaikkan versi ke `X.Y.Z`, perbarui **semua** berkas berikut secara bersamaan agar `CARGO_PKG_VERSION`, workflow rilis, dan metadata proyek tetap konsisten:
1. `crates/app/Cargo.toml` (`version = "X.Y.Z"`) — sumber `APP_VERSION` yang dibaca fitur Check for Updates.
2. `crates/core/Cargo.toml` (`version = "X.Y.Z"`).
3. `src-tauri/Cargo.toml` (`version = "X.Y.Z"`).
4. `src-tauri/tauri.conf.json` (`"version": "X.Y.Z"`).
5. `package.json` (`"version": "X.Y.Z"`).

Setelah mengubah versi di `Cargo.toml`, jalankan perintah build/tes agar `Cargo.lock` ikut tersinkronisasi, dan sebutkan perubahan versi (`vA.B.C → vX.Y.Z`) dalam ringkasan akhir Anda kepada pengguna (beserta pengingat tag `git tag vX.Y.Z && git push origin vX.Y.Z` bila pengguna siap merilis).

## 3. Aturan Kualitas & Keamanan

- Jangan pernah melanggar `#![forbid(unsafe_code)]` pada `crates/app`.
- Operasi blocking (SQLite backup, Google Drive, pemeriksaan & unduhan update) wajib dijalankan di background thread via `app_ctx::run_job` atau `rune::task::spawn`.
- Jangan pernah commit secret atau private key (`UPDATE_SIGNING_KEY`, kredensial Google) ke repository.
- Selalu jalankan verifikasi sebelum menutup tugas perubahan kode Rust:
  ```sh
  cargo test --workspace
  cargo clippy --workspace --all-targets -- -D warnings
  ```
