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

## Daftar uji manual

Pengujian otomatis memakai HTTP palsu dan penyimpan token memori. Sebelum rilis, lakukan pengujian berikut dengan kredensial pengembang dan akun uji:

1. Masuk dengan Google sungguhan, pastikan browser menampilkan layar persetujuan yang benar, lalu pastikan email terlihat pada status aplikasi.
2. Jalankan backup, periksa berkas di Drive **Application data**, lalu unduh dan pulihkan pada data uji. Pastikan aplikasi kembali menampilkan data dari snapshot.
3. Pada Windows, pastikan refresh token bertahan setelah aplikasi ditutup dan dibuka lagi, serta keluar menghapus token dari Windows Credential Manager.
4. Cabut akses aplikasi dari [Akun Google → Koneksi pihak ketiga](https://myaccount.google.com/connections), minta daftar/backup cloud, dan pastikan aplikasi memberi pesan agar pengguna masuk kembali.
5. Jalankan build dengan client ID produksi untuk memastikan layar persetujuan dan konfigurasi publikasi sesuai akun pengembang.

## Untuk pengguna toko

Tekan **Masuk dengan Google** untuk memilih akun dan memberi izin aplikasi menyimpan snapshot cadangan di ruang khusus aplikasi pada Google Drive. Aplikasi hanya mengunggah cadangan; saat pemulihan, seluruh data lokal diganti dengan isi snapshot yang dipilih. Untuk mencabut izin, buka [Koneksi pihak ketiga di Akun Google](https://myaccount.google.com/connections), pilih aplikasi ini, lalu pilih **Hapus akses**.
