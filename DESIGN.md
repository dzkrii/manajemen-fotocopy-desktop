# DESIGN.md: Manajemen Fotocopy

Arah desain untuk aplikasi desktop (`crates/app`) dan halaman unduhan (`landing/`).
Sumber warna: `crates/app/src/theme.rs`. Kalau nilai di sini berbeda dengan kode warna, kode yang benar.
Kotak di dalam kartu memakai radius `control`. Sudut kecil pada tanda grafik boleh di bawah 4.

## Karakter

Aplikasi kerja untuk meja kasir toko fotocopy. Dipakai berulang sepanjang hari, jadi harus tenang,
cepat dibaca, dan tombolnya terasa bisa ditekan.

Dial: ENERGY 1 / RHYTHM 2 / MOTION 1

- Fokus tiap layar: satu aksi utama (Bayar, Tambah, Simpan).
- Motif: struk (garis putus-putus, total rata kanan, angka tabular) dan chip tombol keyboard.
- Gerak hanya umpan balik hover, fokus, dan tekan.

## Warna

| Token | Terang | Krem | Gelap | Malam |
|---|---|---|---|---|
| bg_app | `#f4f5f7` | `#f3ede2` | `#0f1218` | `#09111e` |
| bg_surface | `#ffffff` | `#fffcf5` | `#171b24` | `#0f1a2e` |
| bg_subtle | `#f8f9fb` | `#f8f3ea` | `#1d222d` | `#16233b` |
| border | `#e2e6ed` | `#e2d8c7` | `#2a3140` | `#233554` |
| border_strong | `#cbd2dd` | `#c9bca6` | `#3c465b` | `#344e78` |
| text_primary | `#111827` | `#1f1a14` | `#f3f4f6` | `#eef4ff` |
| text_secondary | `#4b5563` | `#4d4438` | `#cbd5e1` | `#c7d7f0` |
| text_muted | `#5c6472` | `#635748` | `#94a3b8` | `#8fa7cc` |
| accent (teks, ikon) | `#1d4ed8` | `#0f766e` | `#60a5fa` | `#38bdf8` |
| accent_solid (isi tombol) | `#1d4ed8` | `#0f766e` | `#2563eb` | `#0369a1` |
| danger_solid | `#b91c1c` | `#b91c1c` | `#c81e1e` | `#be123c` |

Tema bawaan: Terang (sistem terang) dan Gelap (sistem gelap).

Aturan pakai:

- Aksen hanya untuk aksi utama, pilihan aktif, tautan, dan fokus.
- Hijau, kuning, dan merah hanya untuk status.
- Warna modul (beranda, top bar) dan warna kategori (kasir) berfungsi sebagai **penanda identitas**
  agar menu dan layanan cepat dikenali. Jangan dipakai untuk tombol atau hiasan lain.
- Jangan menulis kode warna langsung di halaman; ambil dari `ThemeTokens`.

## Tombol tactile

Diukur dari contoh pemilik proyek: isi rata, garis terang 1px di atas, sisi sedikit lebih terang,
dan "alas" gelap 2px di bawah. Yang diambil adalah konstruksinya. Warnanya tetap warna tema.

### Konstruksi

| Lapisan | Primer dan bahaya | Sekunder |
|---|---|---|
| Isi | `accent_solid` / `danger_solid`, rata tanpa gradasi | `bg_surface` |
| Garis atas (inset) | 1px putih 45% | tidak ada |
| Ring | 1px putih 20% (inset) | 1px `border_strong` |
| Alas bawah | 2px, warna isi digelapkan 35%, tanpa blur | 2px `border_strong`, tanpa blur |
| Teks dan ikon | putih | `text_primary` |

Warna alas:

| | Terang | Krem | Gelap | Malam |
|---|---|---|---|---|
| Primer | `#13338c` | `#0a4d48` | `#184099` | `#024469` |
| Bahaya | `#781212` | `#781212` | `#821414` | `#7c0c27` |

### State

| State | Perubahan |
|---|---|
| Hover | isi ke `accent_solid_hover` / `danger_solid_hover` / `bg_hover` |
| Tekan | warna tekan (alas tetap; toolkit belum bisa mengubah bayangan per state) |
| Fokus keyboard | ring 2px `focus_ring`, di luar tombol |
| Nonaktif | opasitas 50% |
| Memuat | label diganti ("Menyimpan…"), lebar tidak berubah |

### Varian dan ukuran

- **Primer:** satu per layar atau dialog.
- **Sekunder:** semua aksi lain.
- **Bahaya:** tombol hapus atau batal. Di baris tabel pakai sekunder dengan teks `danger`;
  isi merah penuh hanya untuk konfirmasi akhir di dialog.
- Ukuran: `Large` 44px (Bayar, Transaksi baru), `Regular` 36px (bawaan), `Small` 30px (aksi baris tabel). Padding samping 20 / 16 / 12px.
- Input dan segmented 36px agar sejajar. Target klik buatan sendiri minimal 30px. Baris tabel berisi tombol minimal 36px.
- Ikon 16px di kiri label. Chevron di kanan hanya kalau tombol membuka menu.
- Filter dan tab **bukan** tombol aksi: pakai kontrol segmented atau chip dengan status terpilih yang jelas.

Implementasi ada di `crates/app/src/widgets/mod.rs`. Bayangan harus memakai blur 0.01, bukan 0,
karena rune-kit mengganti warna bayangan ber-blur 0 dengan warna ring tema.

## Radius

| Token | Nilai | Dipakai untuk |
|---|---|---|
| chip | 4 | chip keyboard, badge persegi |
| control | 6 | tombol, input |
| card | 10 | kartu, panel, tabel |
| overlay | 12 | dialog |
| tile | 16 | ubin beranda |
| pill | 999 | chip filter, status |

## Tipografi

Inter (dipakai di halaman unduhan, senada dengan tampilan aplikasi). Angka uang memakai `tnum`.

| Peran | Ukuran / tebal |
|---|---|
| Keterangan kecil | 11 / 500 |
| Meta | 12 / 400 |
| Isi dan tombol | 13 / 500 |
| Subjudul halaman | 14 / 400 |
| Judul kartu | 16 / 600 |
| Angka ringkasan | 20 / 700 |
| Judul halaman, total struk | 24 / 700 |
| Nama toko di beranda | 28 / 700 |

## Jarak dan permukaan

- Kelipatan 4: 4, 8, 12, 16, 20, 24, 32.
- Kartu: `bg_surface`, border 1px `border`, radius 10, padding 20, tanpa bayangan.
- Bayangan hanya untuk tombol (alas), dialog, toast, dan ubin beranda.

## Teks antarmuka

- Bahasa Indonesia, huruf kapital hanya di awal kalimat ("Mulai ulang sekarang").
- Satu istilah untuk satu hal: "cadangan", bukan "backup".
- Tanpa em dash. Nilai kosong ditulis `-`.
- Label tombol menyebut aksinya ("Hapus barang", bukan "OK").

## Halaman unduhan

Memakai tema Terang, tombol tactile yang sama, panel unduh bergaya struk, dan screenshot asli aplikasi
dengan data contoh. Tinggi tombol minimal 48px dan target sentuh minimal 44px.
