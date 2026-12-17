# Spike Kelayakan Migrasi UI: Tauri 2 -> Rune

**Tanggal:** 17 Desember 2026  
**Target aplikasi:** Manajemen Fotocopy Desktop (Windows 10/11, UI Bahasa Indonesia)  
**Repositori referensi Rune:** `https://github.com/anomalyco/rune`  
**Branch & Commit SHA yang dipin:** `dev` — `8389793da430b2373c2d76f155c197057366621a`

---

## Ringkasan Eksekutif

Rune dapat dibangun dan dijalankan secara penuh (baik GUI Vulkan maupun mode headless `--snap` / `--tree` / `cargo test`) di mesin Linux pengembangan ini. Penggunaan memori aplikasi contoh (`hello`) hanya ~50–53 MiB RSS saat berjalan, dibandingkan ~380,5 MiB total RSS pada aplikasi Tauri 2 + WebKitGTK saat ini (~7,4× lebih hemat memori). Seluruh kebutuhan kontrol utama aplikasi fotocopy tersedia di `rune` dan `rune-kit`, kecuali grafik **DonutChart** dan **Heatmap** pada layar Laporan yang harus digambar manual menggunakan `canvas(Shape)` / elemen grid. Target Windows (`x86_64-pc-windows-msvc`) didukung resmi oleh Rune, tetapi cross-compile dari Linux ini belum dapat dijalankan karena toolchain MSVC/Windows SDK (`cargo-xwin`/`xwin`) tidak terpasang; build dan verifikasi akhir Windows tetap mengandalkan runner Windows (`windows-latest`).

---

## 1. Build di Linux dan Dukungan Target `x86_64-pc-windows-msvc`

### Build di Linux (`x86_64-unknown-linux-gnu`)
- **Status:** **Berhasil** dengan `rustc 1.100.1` / `cargo 1.100.1`.
- **Bukti verifikasi:**
  - `cargo build --manifest-path ~/.cache/rune-ref/Cargo.toml -p hello --release` selesai dalam `2m 17s`, menghasilkan binary `target/release/hello` berukuran `33 MiB` (`34.505.808` byte, dengan semua `default-features` aktif).
  - `cargo test --manifest-path ~/.cache/rune-ref/Cargo.toml -p hello` lulus (`1 passed; 0 failed` dalam `0.01s`).
  - `hello --snap /tmp/hello-rel.png --scene on` (dengan fitur `rune/tooling`) berhasil merender PNG secara headless di GPU Vulkan `Intel(R) Graphics (RPL-S)` tanpa membuka jendela.
- **Dependensi runtime Linux:** Rune memuat `libxkbcommon.so.0` dan `libwayland-client.so.0` melalui `dlopen` saat runtime (bukan link-time), sehingga host Linux tanpa header `-dev` tetap bisa mem-build binary. Mode headless `--snap` bahkan tidak memerlukan display server.

### Dukungan Target `x86_64-pc-windows-msvc`
- **Status dukungan Rune:** **Didukung penuh secara native** di repositori Rune:
  - `README.md` menyatakan `x86_64-pc-windows-msvc` adalah target utama Windows (cukup Visual Studio C++ Build Tools).
  - CI Rune (`.github/workflows/linux-windows-tests.yml`) menjalankan test penuh pada `windows-latest` dengan `MSVC + D3D12 WARP`, termasuk crate `rune-win32`, `rune-win-com`, IMM32 IME, Win32 `IFileDialog`, `Shell_NotifyIcon`, GDI `PrintDlgW`, dan `rune bundle` untuk Windows.
  - Rune menyertakan shader DXBC precompiled untuk Windows (`crates/rune/README.md`).
- **Status cross-compile di mesin Linux ini:** **Tidak bisa dieksekusi langsung di mesin ini.**
  - `rustup target list --installed` hanya menampilkan `x86_64-unknown-linux-gnu`.
  - Perkakas cross-link MSVC (`cargo-xwin`, `xwin`) dan SDK Windows/CRT import library tidak tersedia di host Linux ini.
  - **Rekomendasi:** Pertahankan alur rilis seperti pada `docs/RILIS.md` dengan menjalankan build + `rune bundle` Windows di runner GitHub Actions `windows-latest` (atau pasang `cargo-xwin` + target `x86_64-pc-windows-msvc` bila ingin melakukan cross-check dari Linux).

---

## 2. Ketersediaan Komponen di `rune-kit` untuk Kebutuhan Aplikasi

Pemeriksaan dilakukan langsung pada `crates/rune-kit-core/src/` dan `crates/rune-kit/src/`:

| Kebutuhan Aplikasi | Status di `rune` / `rune-kit` | Komponen / API Terkait & Catatan |
| --- | --- | --- |
| **Tabel dengan pagination** | **Tersedia sebagian (virtual table ada, pager custom)** | `rune_kit::Table` + `TableState` + `TableColumn` mendukung header sticky, sort (`on_sort`), resize kolom, seleksi baris, navigasi keyboard, dan virtualisasi (`El::virtual_rows`). Tidak ada widget paginator halaman siap pakai; pola `Pager.svelte` ("Menampilkan X–Y dari Z", tombol Sebelumnya/Berikutnya) dibuat dengan memotong slice data di state + komponen `Button`. |
| **Form input teks, angka, dropdown** | **Tersedia lengkap** | `Field` (label, prefix/suffix, pesan error), `TextInput` / `TextArea`, `NumberField` + `NumberFieldState` (`min`, `max`, `step`, pemisah desimal lokal via `DecimalSymbols`, stepper opsional), serta `Select` dan `Combobox` / `PopupList` untuk dropdown. |
| **Modal / dialog konfirmasi** | **Tersedia lengkap** | `Dialog` mendukung mode modal (focus trap, Escape/klik luar untuk menutup, pengembalian fokus), header, footer tombol aksi (`ButtonVariant::Danger` untuk konfirmasi destruktif), serta `TextInput` untuk alasan pembatalan (`ConfirmDialog`). |
| **Toast** | **Tersedia lengkap** | `Toast`, `ToastRegion`, dan state machine `ToastStack` / `ToastStackState` / `ToastTimer` (auto-dismiss, pause saat hover/focus, role `status` / `alert`). |
| **Tab / segmented control** | **Tersedia lengkap** | `SegmentedControl` (mendukung `.as_tabs()` untuk semantik WAI-ARIA `tablist`/`tab` maupun `radiogroup`), serta `TabStrip` jika butuh tab dengan drag-reorder. |
| **Sidebar** | **Tersedia lengkap** | `Sidebar`, `SidebarSection`, `SidebarHeader`, `SidebarRow`, dan `SplitView` pada `rune_kit::shell`. |
| **Scroll list virtual** | **Tersedia lengkap** | Primitif `El::virtual_rows` di `rune` (hanya me-mount baris terlihat + overscan tanpa rebuild `view` saat scroll), plus `List` / `Sidebar::virtual_rows` / `Table` di `rune-kit`. |
| **Grafik (Donut interaktif, Batang/Garis di Laporan)** | **Sebagian tersedia** | Fitur `chart` pada `rune-kit` menyediakan **`LineChart`** (multi-seri, hover band, label otomatis) dan **`BarChart`** (vertikal/horizontal, hover). **Tidak tersedia** komponen bawaan untuk **`DonutChart`** maupun **`Heatmap`** (`src/lib/components/charts/DonutChart.svelte`, `Heatmap.svelte`) — keduanya harus dibangun di atas `rune::canvas` + `rune::Shape` (busur/lingkaran SVG/path) dan `grid` / `el()` interaktif (`on_hover`, `on_press`). |
| **Date picker** | **Tersedia lengkap** | `DatePicker` (`DatePickerState`), `DateField` (`DateFieldState`), `CalendarRangeState` / `DateRange`, lengkap dengan `DateLabels` untuk melokalisasi nama bulan, nama hari, dan label aksesibilitas ke Bahasa Indonesia. |
| **Dukungan IME & teks Indonesia** | **Tersedia lengkap** | Shaping & wrapping teks memakai `Parley` + `rune-text`, dengan font bawaan `Inter` (fitur `embedded-fonts`) sehingga karakter Latin & simbol Rupiah konsisten di semua OS. Input `TextEdit` terintegrasi dengan `Ime::Preedit`/`Commit` pada Windows (IMM32/TSF), Linux Wayland (`zwp_text_input_v3`) & X11, serta macOS. |

---

## 3. Menjalankan Pekerjaan Lambat di Thread Latar & Pembaruan State UI

Kebutuhan aplikasi: backup lokal/ekspor SQLite dan sinkronisasi/unggah Google Drive yang bersifat blocking network/I/O tanpa membekukan UI.

Rune menyediakan tiga mekanisme utama (terlihat di `crates/rune/README.md`, `crates/rune/src/app/handle.rs`, `crates/rune-core/src/latest.rs`, dan `examples/fetch/src/lib.rs`):

1. **`rune::task::spawn` + `AppHandle::update` / `AppHandle::update_if` (Cocok untuk Google Drive backup & mutasi state bertahap):**
   - Simpan `AppHandle<State>` (diperoleh dari `app.handle()` sebelum `.run()`).
   - Di handler UI, naikkan penghitung urutan/generasi (mis. `s.backup_seq += 1`), set status UI ke `Memproses...`, lalu panggil `rune::task::spawn("gdrive-backup", move || { ... })` untuk menjalankan HTTP/OAuth/SQLite backup di thread pool pekerja.
   - Setelah selesai (atau setiap progres langkah), panggil `handle.update_if(move |s, tx| { if s.backup_seq != seq { return false; } s.status = ...; true })`. `AppHandle` otomatis membangunkan event loop UI (`wake_app`) dan memicu `view` ulang hanya jika closure mengembalikan `true`.
2. **`rune::Latest<T>` + `AppSpec::setup` (`set_waker`) + `AppSpec::poll` (Cocok untuk query/pencarian debounce & latest-wins):**
   - Dipakai saat pengguna mengetik filter cepat (mis. pencarian layanan di Kasir/Riwayat).
   - `Latest::request` menjalankan closure blocking di worker pool (kapasitas konkuren maks 4), membuang hasil lama bila ada request baru, lalu membangunkan `poll` lewat `Waker`.
   - `AppSpec::poll` memanggil `s.loader.take()` dan hanya mengembalikan `true` bila ada hasil baru (menjaga zero-work at rest).
3. **`rune::task::serve`:**
   - Untuk worker thread khusus jangka panjang (mis. penjadwal auto-backup berkala di latar belakang) yang menerima pesan lewat channel dan melaporkan hasil kembali lewat `AppHandle::update`.

---

## 4. Pengukuran RAM (RSS) dan Waktu Start

Semua pengukuran dilakukan langsung pada mesin Linux ini (`x86_64-unknown-linux-gnu`, GPU `Intel(R) Graphics (RPL-S)` / Vulkan).

### A. Rune `examples/hello` (mode release, binary `33 MiB`)

1. **Mode GUI windowed (`./target/release/hello`):**
   - **Cara ukur:** Menjalankan binary release di background dengan `RUNE_GPU_LOG=1` lalu membaca `/proc/<pid>/status` pada t = 1,5 detik dan t = 11,5 detik (setelah timer idle heap trim 10 detik Rune berjalan).
   - **Angka mentah:**
     - **t = 1,5 detik (aktif setelah start):** `VmRSS = 54.016 kB` (**52,75 MiB**), `VmHWM = 54.016 kB`, `RssAnon = 15.056 kB`, `RssFile = 38.908 kB`, `RssShmem = 52 kB`, `Threads = 10`.
     - **t = 11,5 detik (setelah idle trim 10s):** `VmRSS = 51.272 kB` (**50,07 MiB**), `RssAnon = 12.232 kB`, `RssFile = 38.988 kB`, `RssShmem = 52 kB`, `Threads = 10`.
     - *Catatan cold run pertama:* Saat proses pertama kali menginisialisasi pipeline/shader cache di GPU (`task-124`), tercatat `VmHWM = 144.744 kB` / `VmRSS = 120.488 kB`; pada eksekusi-eksekusi berikutnya stabil di **51–54 MiB**.
2. **Waktu start & rendering frame pertama:**
   - **Cara ukur:**
     - `/usr/bin/time -v ./target/release/hello --snap /tmp/hello-rel.png --scene on` (build dengan `--features rune/tooling`).
     - `RUNE_GPU_LOG=1` dan `--native --trace /tmp/hello-marks2.jsonl`.
   - **Angka mentah:**
     - **Headless `--snap` (termasuk init GPU Vulkan + render 1 frame + tulis PNG):** wall-clock `0.07s` (`70 ms`), `MaxRSS = 45.944 kB` (**44,87 MiB**), `gpu init = 27.0–39.2 ms`, `first frame = 8.53–9.68 ms`.
     - **Native window `--native --trace`:** frame 1 dikirim (`cpu-submit`) pada `t = 3.864 ms` (`cpu_ms = 3.87 ms`), frame 2 pada `t = 7.267 ms` (`cpu_ms = 0.33 ms`).

### B. Pembanding: Aplikasi Tauri 2 + SvelteKit Saat Ini (`manajemen-fotocopy-desktop`)

- **Cara ukur:** Build frontend produksi (`bun run build`) dan binary release Tauri (`CARGO_TARGET_DIR=/tmp/tauri-target cargo build --manifest-path src-tauri/Cargo.toml --release`, ukuran binary `9,3 MiB`), menjalankan binary di sesi desktop yang sama selama 3 detik hingga WebKitGTK selesai merender halaman Kasir, lalu membaca `ps` dan `/proc/<pid>/status` untuk proses utama beserta proses anak WebKit.
- **Angka mentah (t = 3 detik setelah start):**
  - `manajemen-fotocopy-desktop` (proses utama GTK + Rust): `VmRSS = 159.472 kB` (**155,73 MiB**)
  - `WebKitWebProcess` (renderer JS/DOM/Svelte): `RSS = 167.156 kB` (**163,24 MiB**)
  - `WebKitNetworkProcess`: `RSS = 63.096 kB` (**61,62 MiB**)
  - **Total gabungan RSS Tauri 2 + WebKitGTK:** `389.680 kB` (**380,55 MiB**).
- **Perbandingan langsung:** Rune `hello` (~50–53 MiB) memakai RAM **~7,4× lebih kecil** dibanding Tauri 2 + WebKitGTK (~380,5 MiB). (Aplikasi fotocopy penuh di Rune tentu akan sedikit lebih besar dari `hello`, tetapi tetap satu proses tanpa overhead engine browser WebView2/WebKit).

---

## 5. Risiko dan Kekurangan yang Ditemukan

1. **Status pre-release dan stabilitas API:**
   - Rune belum 1.0 dan terus berubah cepat pada branch `dev`. Wajib mem-pin satu commit SHA persis di seluruh workspace (`Cargo.toml`) dan melakukan upgrade terkontrol.
2. **Cetak / Printing struk & laporan (`rune::print`):**
   - Rune menyediakan `rune::print` yang memakai Win32 `PrintDlgW` + GDI `StretchDIBits` untuk halaman raster (`Pixels`/`PrintJob::pages`) serta `ShellExecuteW(..., "print", ...)` untuk PDF/HTML.
   - **Risiko:** Cetak struk kasir pada printer thermal (58 mm / 80 mm) di toko fotocopy memerlukan uji langsung di perangkat Windows target untuk memastikan `PaperSize::Custom` dan DPI GDI tidak terpotong atau ter-scale keliru. Dokumentasi Rune sendiri mencatat dialog printer fisik Windows belum diuji secara interaktif di CI.
3. **System Tray (`App::tray`):**
   - Di Windows memakai `Shell_NotifyIcon` pada hidden `WS_POPUP` window (menangani `TaskbarCreated` saat Explorer restart). Kekurangan terdokumentasi di `crates/rune/src/tray/win32.rs`: `TraySpec::accept_file_drops` tidak didukung di Windows (no-op).
4. **Native File Dialog (`native-file-dialog`):**
   - Di Windows memakai COM `IFileOpenDialog` / `IFileSaveDialog` pada thread STA terpisah agar tidak memblokir event loop. Cukup matang untuk ekspor/impor database & cadangan, tetapi tetap perlu verifikasi filter ekstensi dan dialog save di Windows 10/11.
5. **Packaging `rune bundle` untuk Windows:**
   - `rune-cli` (`crates/rune-cli/src/bundle/windows/`) mendukung output direktori portabel (`WinDir`), `.zip` deterministik (`WinZip`), installer self-extracting `RNWINSETUP_V1` (`*-setup.exe`), dan `.msix`.
   - **Kekurangan & risiko:**
     - Pembuatan `.msix` hanya berjalan di host Windows dengan `makeappx`.
     - Penandatanganan Authenticode membutuhkan sertifikat dan perkakas eksternal (`signtool`, `osslsigncode`, atau `jsign`), sama seperti peringatan SmartScreen pada Tauri NSIS di `docs/RILIS.md`.
     - Format `win-setup` Rune berbeda dari NSIS pada Tauri saat ini; jalur data `%APPDATA%\id.fotocopy.manajemen` (SQLite + pengaturan) harus dipertahankan secara eksplisit agar migrasi dari versi Tauri tidak kehilangan data toko.
6. **Komponen grafik & ukuran binary:**
   - `DonutChart` interaktif dan `Heatmap` di layar Laporan harus ditulis sendiri memakai `canvas(Shape)`.
   - Binary default dengan fitur penuh berukuran ~33 MiB (lebih besar dari binary Rust Tauri 9,3 MiB karena memuat compiler WGSL/shader/media/tooling), namun dapat diperkecil signifikan pada build rilis produksi dengan `default-features = false` dan menonaktifkan `tooling`, `media`, serta `devtools`.
