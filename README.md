# Manajemen Fotocopy

Aplikasi desktop untuk membantu operasional satu toko fotokopi, dibuat dengan Tauri 2, SvelteKit, TypeScript, dan SQLite.

## Prasyarat pengembangan

- [Bun](https://bun.sh/) dan Rust stable melalui [rustup](https://rustup.rs/).
- Windows 10/11: Microsoft C++ Build Tools untuk build. WebView2 Runtime diperlukan untuk menjalankan aplikasi Tauri lama; aplikasi Rune yang dirilis tidak memerlukannya.
- Linux: dependensi Tauri, termasuk `build-essential`, `curl`, `wget`, `file`, `libssl-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libwebkit2gtk-4.1-dev`, dan `patchelf`.

## Perintah

```sh
bun install --frozen-lockfile
bun run tauri dev       # pengembangan desktop
bun run check           # pemeriksaan Svelte dan TypeScript
bun run build           # build frontend
cd src-tauri && cargo test
cd src-tauri && cargo clippy -- -D warnings
```

Rilis Windows dibangun oleh GitHub Actions di `windows-latest`. Lihat [panduan rilis](docs/RILIS.md) untuk membuat tag, memasang installer, dan mencadangkan data.
