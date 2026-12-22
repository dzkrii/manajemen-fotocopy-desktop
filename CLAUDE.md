# CLAUDE.md — Panduan Claude untuk Manajemen Fotocopy Desktop

Seluruh aturan proyek didefinisikan di `AGENTS.md` dan berlaku penuh di sini. Berikut ringkasan dan aturan wajib yang harus selalu dipatuhi:

## 1. Arsitektur Proyek

- **`crates/core`**: logika domain, SQLite, pencadangan lokal & Google Drive, modul auto-update (`crates/core/src/updater.rs`), serta CLI penandatangan rilis (`release-tool`).
- **`crates/app`**: aplikasi desktop native berbasis **Rune** (`fotocopy-app`), dengan `#![forbid(unsafe_code)]`.
- **`src-tauri/` & `src/`**: aplikasi Tauri/SvelteKit warisan.

## 2. Aturan Wajib Versioning (SemVer: `MAJOR.MINOR.PATCH`)

Aplikasi ini mendukung **Check for Updates & In-App Self-Update** dari GitHub Releases (`latest.json`). **Setiap kali membuat pembaruan/perubahan rilis pada aplikasi, WAJIB menaikkan versi secara otomatis agar tidak kelupaan.**

- Versi awal dimulai dari **`0.1.0`**.
- Ikuti pola Semantic Versioning **`MAJOR.MINOR.PATCH`**:
  - **`PATCH`** (`0.1.0` → `0.1.1`): perbaikan bug, penyesuaian UI kecil, perbaikan teks, optimasi/stabilitas.
  - **`MINOR`** (`0.1.0` → `0.2.0`): fitur baru yang kompatibel ke belakang atau migrasi database baru yang kompatibel.
  - **`MAJOR`** (`0.x.y` → `1.0.0`, `1.x.y` → `2.0.0`): rilis produksi besar atau perubahan *breaking* (konfirmasi ke pengguna sebelum menaikkan `MAJOR`).
- Pengecualian: jangan naikkan versi jika perubahan murni dokumentasi internal / komentar tanpa dampak pada biner, atau jika pengguna secara eksplisit meminta versi tetap sama.

### Berkas Versi yang Harus Diperbarui Bersamaan
Setiap kenaikan versi ke `X.Y.Z` wajib memperbarui kelima berkas ini secara konsisten:
1. `crates/app/Cargo.toml` (`version = "X.Y.Z"`) — dibaca langsung oleh `APP_VERSION` pada fitur Check for Updates.
2. `crates/core/Cargo.toml` (`version = "X.Y.Z"`).
3. `src-tauri/Cargo.toml` (`version = "X.Y.Z"`).
4. `src-tauri/tauri.conf.json` (`"version": "X.Y.Z"`).
5. `package.json` (`"version": "X.Y.Z"`).

Pastikan `Cargo.lock` ikut terbarui setelah perubahan `Cargo.toml`, dan laporkan kenaikan versi (`vA.B.C → vX.Y.Z`) dalam jawaban akhir.

## 3. Keamanan & Verifikasi

- Jangan pernah commit `UPDATE_SIGNING_KEY` atau secret lainnya ke repository.
- Operasi jaringan/disk yang blocking harus dijalankan di background thread (`app_ctx::run_job` atau `rune::task::spawn`).
- Sebelum menyelesaikan perubahan kode, jalankan:
  ```sh
  cargo test --workspace
  cargo clippy --workspace --all-targets -- -D warnings
  ```
