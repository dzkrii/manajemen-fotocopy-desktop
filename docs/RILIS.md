# Rilis & Pembaruan Aplikasi (Windows & Linux)

Aplikasi desktop **Manajemen Fotocopy** (`fotocopy-app`) mendukung pembaruan langsung dari dalam aplikasi (*in-app self-update*) melalui GitHub Releases publik dengan verifikasi **SHA-256 + tanda tangan Ed25519**.

## 1. Penyiapan Kunci Tanda Tangan (Sekali Saja)

Agar setiap build rilis dapat memverifikasi keaslian biner yang diunduh, buat pasangan kunci Ed25519 satu kali:

```sh
cargo run -p fotocopy-core --bin release-tool -- keygen
```

Perintah tersebut mencetak dua nilai:
1. `UPDATE_SIGNING_KEY` (**private key**, rahasia): simpan sebagai **GitHub Actions Secret** di *Settings → Secrets and variables → Actions → New repository secret* dengan nama `UPDATE_SIGNING_KEY`. **Jangan pernah commit private key ke repository.**
2. `FOTOCOPY_UPDATE_PUBKEY` (**public key**): otomatis diturunkan oleh workflow GitHub Actions dari `UPDATE_SIGNING_KEY` lalu ditanam ke biner rilis saat compile. Untuk build rilis lokal yang ingin mengetes verifikasi terhadap GitHub Releases, Anda bisa mengeset `FOTOCOPY_UPDATE_PUBKEY=<public_key>` sebelum `cargo build --release -p fotocopy-app`.

## 2. Aturan Versioning (SemVer)

Aplikasi memulai rilis dari **`0.1.0`** dan mengikuti Semantic Versioning (`MAJOR.MINOR.PATCH`):
- **PATCH (`0.1.0` → `0.1.1`)**: perbaikan bug, perbaikan tampilan kecil, atau optimasi internal.
- **MINOR (`0.1.0` → `0.2.0`)**: fitur baru yang kompatibel ke belakang (termasuk migrasi database baru).
- **MAJOR (`0.x.y` → `1.0.0`, `1.x.y` → `2.0.0`)**: rilis stabil utama atau perubahan *breaking*.

Pastikan versi selalu sinkron di seluruh berkas berikut sebelum membuat tag:
- `crates/app/Cargo.toml`
- `crates/core/Cargo.toml`
- `src-tauri/Cargo.toml`
- `src-tauri/tauri.conf.json`
- `package.json`

## 3. Membuat Rilis Baru

1. Pastikan seluruh berkas versi sudah dinaikkan ke `X.Y.Z` dan tes lulus (`cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`).
2. Commit perubahan, lalu buat dan dorong tag sesuai versi:

   ```sh
   git tag v0.1.0
   git push origin v0.1.0
   ```

3. Workflow **Desktop release (Windows & Linux)** ([release.yml](../.github/workflows/release.yml)) akan otomatis:
   - Membangun `fotocopy-app-windows-x86_64.exe` dan `fotocopy-app-linux-x86_64` dengan `FOTOCOPY_UPDATE_PUBKEY` tertanam.
   - Membungkus biner Windows yang sama dalam `fotocopy-setup-windows-x86_64.exe` dan menguji pemasangan serta uninstall.
   - Menandatangani metadata pembaruan untuk kedua biner dengan `UPDATE_SIGNING_KEY` dan mencatat hash installer di `SHA256SUMS.txt`.
   - Menerbitkan GitHub Release `vX.Y.Z` sebagai *latest release*.

### Installer Windows

Untuk mencoba installer sebelum merilis, jalankan workflow di atas secara manual dengan opsi `build_only` aktif. Ambil `fotocopy-setup-windows-x86_64.exe` dari artefak `fotocopy-windows`. GitHub Release tidak dibuat.

Untuk membuat installer secara lokal di Windows:

```powershell
cargo build --release -p fotocopy-app --locked
.\packaging\windows\build-installer.ps1
```

Installer tersedia di `dist/fotocopy-setup-windows-x86_64.exe`. Instalasi dilakukan untuk akun pengguna saat ini, di `%LOCALAPPDATA%\Programs\Manajemen Fotocopy`, tanpa hak administrator. Cari **Manajemen Fotocopy** di Start Menu untuk membukanya, atau di **Installed apps** untuk menghapusnya. Uninstall tidak menghapus data toko. Versi portable tetap tersedia sebagai `fotocopy-app-windows-x86_64.exe`.

Installer ini belum menggunakan Authenticode. SmartScreen masih dapat menampilkan peringatan penerbit yang tidak dikenal.

## 4. Alur In-App Update pada Pengguna

- Saat aplikasi dibuka, `fotocopy-app` memeriksa `latest.json` secara diam-diam di background (offline tidak memunculkan galat).
- Jika ditemukan versi SemVer yang lebih tinggi, notifikasi muncul sebagai banner di **Beranda**, pil **Update vX.Y.Z** di **Top Bar**, toast, dan kartu **Pembaruan Aplikasi** di **Pengaturan**.
- Saat pengguna memilih **Unduh & Perbarui**, aplikasi:
  1. Mengunduh biner platform yang sesuai (`windows-x86_64` / `linux-x86_64`) dengan indikator progres.
  2. Memverifikasi hash **SHA-256** dan tanda tangan **Ed25519** (terikat pada `version + platform + sha256`).
  3. Membuat cadangan database lokal otomatis (`auto-*.db`) sebagai pengaman sebelum migrasi/upgrade.
  4. Mengganti biner secara aman (`self-replace`) dan memulai ulang aplikasi otomatis.

## 5. Lokasi Data & Pencadangan

Identifier aplikasi adalah `id.fotocopy.manajemen`:
- **Windows**: `%APPDATA%\id.fotocopy.manajemen`
- **Linux**: `~/.config/id.fotocopy.manajemen`

Pertahankan identifier ini di setiap rilis agar pembaruan tetap membaca database dan pengaturan toko yang sudah ada.
