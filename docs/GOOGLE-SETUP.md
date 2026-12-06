# Menyiapkan Google Drive untuk pengembang

1. Buat proyek di [Google Cloud Console](https://console.cloud.google.com/) dan pilih proyek tersebut.
2. Buka **APIs & Services → Library**, cari **Google Drive API**, lalu aktifkan.
3. Buka **Google Auth Platform → Branding** (atau OAuth consent screen pada tampilan lama). Atur nama aplikasi dan email dukungan.
4. Pada **Audience**, pilih **External**. Pada **Data Access**, tambahkan scope `https://www.googleapis.com/auth/drive.appdata`, `openid`, dan `email`.
5. Ubah status publikasi ke **In production**. Refresh token aplikasi External berstatus **Testing** dapat kedaluwarsa setelah 7 hari. Untuk scope terbatas `drive.appdata` serta identitas `openid`/`email`, verifikasi aplikasi Google semestinya tidak diperlukan sebagai scope sensitif/restricted; klasifikasi dan kebijakan Google dapat berubah, jadi pastikan pada [daftar scope OAuth resmi](https://developers.google.com/identity/protocols/oauth2/scopes) dan halaman verifikasi konsol sebelum rilis.
6. Buat kredensial **OAuth client ID** dengan tipe aplikasi **Desktop app**. Simpan Client ID dan Client secret.

## Build lokal

Atur `GOOGLE_CLIENT_ID` dan `GOOGLE_CLIENT_SECRET` di lingkungan proses build `cargo`/`tauri`. `option_env!` membacanya saat kompilasi. Untuk override pengujian tanpa rebuild, buat `google-oauth.json` di folder data aplikasi:

```json
{
  "client_id": "CLIENT_ID_ANDA.apps.googleusercontent.com",
  "client_secret": "CLIENT_SECRET_ANDA"
}
```

Hapus file itu setelah selesai menguji. Tanpa konfigurasi build maupun file ini, fitur melaporkan `configured: false`.

## CI dan pengujian

Tambahkan repository secrets `GOOGLE_CLIENT_ID` dan `GOOGLE_CLIENT_SECRET` di GitHub (**Settings → Secrets and variables → Actions**). Workflow release meneruskannya hanya ke langkah build.

Untuk menguji login, unggah/unduh, dan pemulihan, jalankan aplikasi build lokal dengan client milik pengembang, pilih **Masuk dengan Google**, setujui izin, lalu cek bahwa backup muncul pada Google Drive → **Storage → Application data** (folder tersembunyi khusus aplikasi). Lakukan uji pemulihan pada salinan data yang aman. Untuk menguji login ulang, buka [Akun Google → Koneksi pihak ketiga](https://myaccount.google.com/connections), pilih aplikasi, lalu cabut akses.

Client secret pada tipe **Desktop app** tidak benar-benar rahasia: aplikasi desktop yang didistribusikan tidak dapat menyembunyikan rahasia dari pemilik perangkat. Jangan menanam kredensial pengguna; refresh token pengguna disimpan melalui Windows Credential Manager.
