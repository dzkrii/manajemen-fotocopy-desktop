# Rilis Windows

## Membuat rilis

1. Naikkan versi semver di `package.json` dan samakan dengan `version` pada `src-tauri/tauri.conf.json`.
2. Commit perubahan, lalu buat dan dorong tag versi dari commit yang akan dirilis:

   ```sh
   git tag v0.1.0
   git push origin v0.1.0
   ```

3. Workflow **Windows release** membangun installer NSIS di `windows-latest`, mengunggahnya sebagai artifact workflow, dan menyiapkan draft GitHub Release. Periksa artifact dan draft sebelum menerbitkan release.

Workflow juga dapat dijalankan melalui `workflow_dispatch`; dalam mode ini tag draft dibentuk dari versi di `tauri.conf.json`.

## Memasang di PC toko

Unduh installer `.exe` NSIS dari artifact workflow atau draft release. Jalankan installer dan pilih bahasa Indonesia atau English. Instalasi default hanya untuk akun Windows yang sedang masuk (per-user); pemasangan tidak memerlukan hak administrator. Installer mengunduh dan menjalankan WebView2 Bootstrapper bila WebView2 belum tersedia, sehingga PC harus tersambung ke internet pada saat itu. Setelah instalasi, buka Manajemen Fotocopy dari Start Menu.

Sebelum mengganti atau menginstal ulang aplikasi, tutup aplikasi. Lakukan uji pada Windows 10/11 yang akan dipakai toko dengan akun pengguna yang sama.

## Lokasi dan pencadangan data

Identifier aplikasi saat ini adalah `id.fotocopy.manajemen`. Data lokal Tauri berada di `%APPDATA%\id.fotocopy.manajemen` untuk akun Windows yang menjalankan aplikasi (umumnya `C:\Users\<nama>\AppData\Roaming\id.fotocopy.manajemen`). File database dan struktur di dalamnya bergantung pada implementasi aplikasi.

Untuk cadangan manual, tutup aplikasi terlebih dahulu, salin seluruh folder tersebut ke media lain yang aman, lalu simpan salinan dengan tanggal. Untuk pemulihan, tutup aplikasi dan salin kembali folder cadangan ke lokasi yang sama. Jangan mengandalkan salinan saat aplikasi sedang aktif karena perubahan terakhir mungkin belum tertulis.

> Mengubah identifier setelah rilis mengubah lokasi data aplikasi. Aplikasi versi baru dapat terlihat seperti instalasi terpisah dan tidak menemukan data pada folder identifier lama. Pertahankan identifier untuk pembaruan; jika harus berubah, migrasikan data secara sengaja.

## SmartScreen dan code signing

Installer yang belum ditandatangani dapat memunculkan peringatan Microsoft Defender SmartScreen karena penerbit belum dikenal atau reputasi unduhannya masih rendah. Pengguna dapat memeriksa sumber unduhan dan penerbit sebelum memilih **More info** lalu **Run anyway**. Jangan abaikan peringatan untuk installer dari sumber yang tidak dipercaya.

Code signing bersifat opsional dan tidak diperlukan untuk build dasar. Untuk rilis publik, organisasi dapat memperoleh sertifikat code-signing yang sesuai dan mengonfigurasi penandatanganan Windows Tauri di workflow menggunakan secret GitHub untuk sertifikat dan password. Jangan menyimpan sertifikat atau password di repository; dokumentasi Tauri menjelaskan konfigurasi penandatanganan sesuai jenis sertifikat yang digunakan. Validasi proses penandatanganan dan timestamp pada runner Windows sebelum mengandalkannya untuk rilis toko.

## Menguji installer

1. Ambil artifact `.exe` dari workflow atau draft GitHub Release.
2. Uji pemasangan bersih pada mesin/VM Windows 10 dan Windows 11 dengan akun pengguna biasa. Pastikan alur WebView2 berjalan pada sistem tanpa runtime tersebut dan dengan koneksi internet.
3. Buka aplikasi, periksa ukuran jendela, jalankan alur kerja toko, lalu tutup dan buka kembali untuk memastikan data bertahan.
4. Pasang versi baru di atas versi sebelumnya dan pastikan data tetap terbaca.
5. Uji pencadangan dan pemulihan dengan salinan data terpisah sebelum menggunakan installer di PC operasional.
