//! Import stok dan layanan dari Excel: membuat template, membaca, memeriksa, lalu menyimpan.
//!
//! Alurnya [`template`] -> diisi pengguna -> [`baca`] -> [`periksa`] -> [`terapkan`].

mod template;

use std::collections::{HashMap, HashSet};
use std::io::Cursor;

use calamine::{Data, Range, Reader, Xlsx};
use rusqlite::Connection;

use crate::modal;
use crate::services::{self, PriceTier, Service, ServiceInput, StockUsage};
use crate::stock::{self, StockItem, StockItemInput};

pub use template::template;

const LEMBAR_STOK: &str = "Stok";
const LEMBAR_LAYANAN: &str = "Layanan";

const NAMA_BARANG: &str = "Nama barang";
const SATUAN: &str = "Satuan";
const JUMLAH_STOK: &str = "Jumlah stok";
const MODAL: &str = "Modal per satuan";
const BATAS_MINIMUM: &str = "Batas minimum";
const NAMA_LAYANAN: &str = "Nama layanan";
const KATEGORI: &str = "Kategori";
const HARGA_DASAR: &str = "Harga dasar";
const GROSIR: [(&str, &str); 3] = [
    ("Mulai jumlah 1", "Harga grosir 1"),
    ("Mulai jumlah 2", "Harga grosir 2"),
    ("Mulai jumlah 3", "Harga grosir 3"),
];
const BAHAN: [(&str, &str); 4] = [
    ("Bahan 1", "Pakai per satuan 1"),
    ("Bahan 2", "Pakai per satuan 2"),
    ("Bahan 3", "Pakai per satuan 3"),
    ("Bahan 4", "Pakai per satuan 4"),
];

/// Pasangan nilai di basis data dan label di Excel.
const DAFTAR_KATEGORI: [(&str, &str); 7] = [
    ("fotocopy", "Fotocopy"),
    ("print", "Print"),
    ("scan", "Scan"),
    ("jilid", "Jilid"),
    ("laminating", "Laminating"),
    ("atk", "ATK"),
    ("lainnya", "Lainnya"),
];
const DAFTAR_SATUAN: [(&str, &str); 4] = [
    ("lembar", "Lembar"),
    ("pcs", "Pcs"),
    ("jilid", "Jilid"),
    ("file", "File"),
];

#[derive(Debug, Clone, PartialEq)]
struct BarisStok {
    baris: u32,
    nama: String,
    satuan: String,
    jumlah: Option<f64>,
    modal: Option<f64>,
    minimum: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
struct BarisLayanan {
    baris: u32,
    nama: String,
    kategori: &'static str,
    satuan: &'static str,
    harga: i64,
    grosir: Vec<(i64, i64)>,
    bahan: Vec<(String, f64)>,
}

/// Kesalahan isi yang bisa diperbaiki pengguna di Excel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalatBaris {
    pub lembar: &'static str,
    /// Nomor baris seperti yang terlihat di Excel.
    pub baris: u32,
    pub pesan: String,
}

/// Isi berkas Excel yang sudah dibaca, belum dibandingkan dengan basis data.
#[derive(Debug, Clone, Default)]
pub struct Berkas {
    stok: Vec<BarisStok>,
    layanan: Vec<BarisLayanan>,
    galat: Vec<GalatBaris>,
}

/// Perkiraan hasil import sebelum disimpan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ringkasan {
    pub stok_baru: usize,
    pub stok_diperbarui: usize,
    pub layanan_baru: usize,
    pub layanan_diperbarui: usize,
    /// Barang baru yang jumlahnya diisi tetapi modalnya tidak, sehingga labanya belum bisa dihitung.
    pub tanpa_modal: usize,
    pub galat: Vec<GalatBaris>,
}

impl Ringkasan {
    pub fn jumlah_stok(&self) -> usize {
        self.stok_baru + self.stok_diperbarui
    }
    pub fn jumlah_layanan(&self) -> usize {
        self.layanan_baru + self.layanan_diperbarui
    }
    pub fn total(&self) -> usize {
        self.jumlah_stok() + self.jumlah_layanan()
    }
}

/// Bentuk pembanding nama: spasi dirapikan dan huruf besar kecil diabaikan.
fn kunci(nama: &str) -> String {
    nama.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn teks(sel: &Data) -> String {
    let mentah = match sel {
        Data::Empty => String::new(),
        lain => lain.to_string(),
    };
    mentah.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Membaca angka yang diketik orang Indonesia: "Rp 1.500", "1.500,25", "0,5", atau "0.125".
///
/// `Ok(None)` berarti kosong, `Err` berarti bukan angka.
fn angka_teks(mentah: &str) -> Result<Option<f64>, ()> {
    let s = mentah.trim().to_lowercase();
    let s: String = s
        .strip_prefix("rp")
        .map(|s| s.trim_start_matches('.'))
        .unwrap_or(&s)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if s.is_empty() {
        return Ok(None);
    }
    let bagian: Vec<&str> = s.trim_start_matches('-').split('.').collect();
    let ribuan = bagian.len() > 1
        && matches!(bagian[0].len(), 1..=3)
        && bagian[0] != "0"
        && bagian[1..].iter().all(|b| b.len() == 3);
    let s = if s.contains(',') {
        s.replace('.', "").replace(',', ".")
    } else if ribuan {
        s.replace('.', "")
    } else {
        s
    };
    if !s
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
    {
        return Err(());
    }
    s.parse().map(Some).map_err(|_| ())
}

/// Angka dari kolom isian; `None` bila kosong atau bukan angka.
pub fn parse_angka(teks: &str) -> Option<f64> {
    angka_teks(teks).ok().flatten()
}

fn angka(sel: &Data) -> Result<Option<f64>, ()> {
    let nilai = match sel {
        Data::Empty => return Ok(None),
        Data::Int(v) => *v as f64,
        Data::Float(v) => *v,
        Data::String(s) => return angka_teks(s),
        _ => return Err(()),
    };
    if nilai.is_finite() {
        Ok(Some(nilai))
    } else {
        Err(())
    }
}

/// Tabel pada satu lembar, dengan kolom dicari dari judulnya sehingga boleh dipindah.
struct Tabel<'a> {
    lembar: &'static str,
    kolom: HashMap<String, usize>,
    isi: Vec<(u32, &'a [Data])>,
}

impl<'a> Tabel<'a> {
    fn baru(
        lembar: &'static str,
        judul_awal: &str,
        wajib: &[&str],
        range: &'a Range<Data>,
    ) -> Result<Self, String> {
        let judul = |sel: &Data| kunci(&teks(sel).replace('*', " "));
        let mulai = range.start().map_or(0, |(baris, _)| baris);
        let baris_judul = range
            .rows()
            .take(20)
            .position(|r| r.iter().any(|c| judul(c) == kunci(judul_awal)))
            .ok_or_else(|| {
                format!(
                    "Judul kolom \"{judul_awal}\" tidak ditemukan di lembar {lembar}. Unduh ulang template lalu pindahkan data Anda ke sana."
                )
            })?;
        let kolom: HashMap<String, usize> = range
            .rows()
            .nth(baris_judul)
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, sel)| (judul(sel), i))
            .collect();
        for nama in wajib {
            if !kolom.contains_key(&kunci(nama)) {
                return Err(format!(
                    "Kolom \"{nama}\" tidak ditemukan di lembar {lembar}. Unduh ulang template lalu pindahkan data Anda ke sana."
                ));
            }
        }
        let isi = range
            .rows()
            .enumerate()
            .skip(baris_judul + 1)
            .filter(|(_, r)| r.iter().any(|c| !teks(c).is_empty()))
            .map(|(i, r)| (mulai + i as u32 + 1, r))
            .collect();
        Ok(Self { lembar, kolom, isi })
    }

    fn sel(&self, baris: &'a [Data], nama: &str) -> &'a Data {
        self.kolom
            .get(&kunci(nama))
            .and_then(|i| baris.get(*i))
            .unwrap_or(&Data::Empty)
    }
}

/// Pengumpul kesalahan untuk satu baris.
struct Pemeriksa<'a> {
    lembar: &'static str,
    baris: u32,
    galat: &'a mut Vec<GalatBaris>,
}

impl Pemeriksa<'_> {
    fn tolak(&mut self, pesan: impl Into<String>) {
        self.galat.push(GalatBaris {
            lembar: self.lembar,
            baris: self.baris,
            pesan: pesan.into(),
        });
    }

    fn wajib(&mut self, sel: &Data, nama: &str) -> Option<String> {
        let isi = teks(sel);
        if isi.is_empty() {
            self.tolak(format!("{nama} belum diisi."));
            return None;
        }
        Some(isi)
    }

    fn pilihan(
        &mut self,
        sel: &Data,
        nama: &str,
        daftar: &[(&'static str, &'static str)],
    ) -> Option<&'static str> {
        let isi = self.wajib(sel, nama)?;
        let hasil = daftar
            .iter()
            .find(|(nilai, label)| kunci(&isi) == *nilai || kunci(&isi) == kunci(label));
        if hasil.is_none() {
            let label: Vec<_> = daftar.iter().map(|(_, l)| *l).collect();
            self.tolak(format!(
                "{nama} \"{isi}\" tidak dikenal. Pilih {}.",
                label.join(", ")
            ));
        }
        hasil.map(|(nilai, _)| *nilai)
    }

    /// Angka nol atau lebih. `Err` berarti kesalahannya sudah dicatat.
    fn angka(&mut self, sel: &Data, nama: &str) -> Result<Option<f64>, ()> {
        match angka(sel) {
            Ok(Some(v)) if v < 0.0 => {
                self.tolak(format!("{nama} tidak boleh kurang dari 0."));
                Err(())
            }
            Ok(v) => Ok(v),
            Err(()) => {
                self.tolak(format!("{nama} \"{}\" bukan angka.", teks(sel)));
                Err(())
            }
        }
    }

    fn bulat(&mut self, sel: &Data, nama: &str) -> Result<Option<i64>, ()> {
        match self.angka(sel, nama)? {
            Some(v) if v.fract() != 0.0 || v > 1e15 => {
                self.tolak(format!("{nama} harus angka bulat."));
                Err(())
            }
            v => Ok(v.map(|v| v as i64)),
        }
    }
}

fn baca_stok(tabel: &Tabel<'_>, berkas: &mut Berkas) {
    for (baris, sel) in &tabel.isi {
        let mut p = Pemeriksa {
            lembar: tabel.lembar,
            baris: *baris,
            galat: &mut berkas.galat,
        };
        let nama = p.wajib(tabel.sel(sel, NAMA_BARANG), NAMA_BARANG);
        let satuan = p.wajib(tabel.sel(sel, SATUAN), SATUAN);
        let jumlah = p.angka(tabel.sel(sel, JUMLAH_STOK), JUMLAH_STOK);
        let modal = p.angka(tabel.sel(sel, MODAL), MODAL);
        let minimum = p.angka(tabel.sel(sel, BATAS_MINIMUM), BATAS_MINIMUM);
        if let (Some(nama), Some(satuan), Ok(jumlah), Ok(modal), Ok(minimum)) =
            (nama, satuan, jumlah, modal, minimum)
        {
            berkas.stok.push(BarisStok {
                baris: *baris,
                nama,
                satuan,
                jumlah,
                modal,
                minimum,
            });
        }
    }
}

fn baca_grosir(
    p: &mut Pemeriksa<'_>,
    tabel: &Tabel<'_>,
    sel: &[Data],
) -> Result<Vec<(i64, i64)>, ()> {
    let mut hasil: Vec<(i64, i64)> = Vec::new();
    let mut gagal = false;
    for (kolom_mulai, kolom_harga) in GROSIR {
        let mulai = p.bulat(ambil(tabel, sel, kolom_mulai), kolom_mulai);
        let harga = p.bulat(ambil(tabel, sel, kolom_harga), kolom_harga);
        match (mulai, harga) {
            (Ok(None), Ok(None)) => {}
            (Ok(Some(mulai)), Ok(Some(harga))) => {
                if mulai < 2 {
                    p.tolak(format!("{kolom_mulai} minimal 2."));
                    gagal = true;
                } else if hasil.iter().any(|(m, _)| *m == mulai) {
                    p.tolak(format!("{kolom_mulai} sama dengan tingkat grosir lain."));
                    gagal = true;
                } else {
                    hasil.push((mulai, harga));
                }
            }
            (Ok(Some(_)), Ok(None)) => {
                p.tolak(format!("{kolom_harga} belum diisi."));
                gagal = true;
            }
            (Ok(None), Ok(Some(_))) => {
                p.tolak(format!("{kolom_mulai} belum diisi."));
                gagal = true;
            }
            _ => gagal = true,
        }
    }
    if gagal { Err(()) } else { Ok(hasil) }
}

fn baca_bahan(
    p: &mut Pemeriksa<'_>,
    tabel: &Tabel<'_>,
    sel: &[Data],
) -> Result<Vec<(String, f64)>, ()> {
    let mut hasil: Vec<(String, f64)> = Vec::new();
    let mut gagal = false;
    for (kolom_nama, kolom_pakai) in BAHAN {
        let nama = teks(ambil(tabel, sel, kolom_nama));
        let Ok(pakai) = p.angka(ambil(tabel, sel, kolom_pakai), kolom_pakai) else {
            gagal = true;
            continue;
        };
        if nama.is_empty() {
            if pakai.is_some() {
                p.tolak(format!("{kolom_nama} belum diisi."));
                gagal = true;
            }
        } else if pakai == Some(0.0) {
            p.tolak(format!("{kolom_pakai} harus lebih dari 0."));
            gagal = true;
        } else if hasil.iter().any(|(n, _)| kunci(n) == kunci(&nama)) {
            p.tolak(format!("{kolom_nama} sama dengan bahan lain di baris ini."));
            gagal = true;
        } else {
            hasil.push((nama, pakai.unwrap_or(1.0)));
        }
    }
    if gagal { Err(()) } else { Ok(hasil) }
}

fn ambil<'s>(tabel: &Tabel<'_>, sel: &'s [Data], nama: &str) -> &'s Data {
    tabel
        .kolom
        .get(&kunci(nama))
        .and_then(|i| sel.get(*i))
        .unwrap_or(&Data::Empty)
}

fn baca_layanan(tabel: &Tabel<'_>, berkas: &mut Berkas) {
    for (baris, sel) in &tabel.isi {
        let mut p = Pemeriksa {
            lembar: tabel.lembar,
            baris: *baris,
            galat: &mut berkas.galat,
        };
        let nama = p.wajib(tabel.sel(sel, NAMA_LAYANAN), NAMA_LAYANAN);
        let kategori = p.pilihan(tabel.sel(sel, KATEGORI), KATEGORI, &DAFTAR_KATEGORI);
        let satuan = p.pilihan(tabel.sel(sel, SATUAN), SATUAN, &DAFTAR_SATUAN);
        let harga = match p.bulat(tabel.sel(sel, HARGA_DASAR), HARGA_DASAR) {
            Ok(None) => {
                p.tolak(format!("{HARGA_DASAR} belum diisi."));
                None
            }
            Ok(v) => v,
            Err(()) => None,
        };
        let grosir = baca_grosir(&mut p, tabel, sel);
        let bahan = baca_bahan(&mut p, tabel, sel);
        if let (Some(nama), Some(kategori), Some(satuan), Some(harga), Ok(grosir), Ok(bahan)) =
            (nama, kategori, satuan, harga, grosir, bahan)
        {
            berkas.layanan.push(BarisLayanan {
                baris: *baris,
                nama,
                kategori,
                satuan,
                harga,
                grosir,
                bahan,
            });
        }
    }
}

fn tolak_kembar<'a>(
    lembar: &'static str,
    isi: impl Iterator<Item = (u32, &'a str)>,
    galat: &mut Vec<GalatBaris>,
) {
    let mut pertama: HashMap<String, u32> = HashMap::new();
    for (baris, nama) in isi {
        if let Some(awal) = pertama.get(&kunci(nama)) {
            galat.push(GalatBaris {
                lembar,
                baris,
                pesan: format!("\"{nama}\" sudah ada di baris {awal}. Hapus salah satunya."),
            });
        } else {
            pertama.insert(kunci(nama), baris);
        }
    }
}

/// Membaca berkas `.xlsx`. `Err` hanya untuk berkas yang tidak bisa dipakai sama sekali;
/// kesalahan isi per baris dikumpulkan supaya bisa ditampilkan sekaligus.
pub fn baca(bytes: &[u8]) -> Result<Berkas, String> {
    let mut buku: Xlsx<_> = Xlsx::new(Cursor::new(bytes)).map_err(|_| {
        "Berkas tidak bisa dibaca. Pastikan formatnya .xlsx dan tidak dikunci kata sandi."
            .to_string()
    })?;
    let mut lembar = |nama: &str| -> Result<Option<Range<Data>>, String> {
        let Some(asli) = buku
            .sheet_names()
            .iter()
            .find(|n| kunci(n) == kunci(nama))
            .cloned()
        else {
            return Ok(None);
        };
        buku.worksheet_range(&asli)
            .map(Some)
            .map_err(|_| format!("Lembar {nama} tidak bisa dibaca."))
    };
    let stok = lembar(LEMBAR_STOK)?;
    let layanan = lembar(LEMBAR_LAYANAN)?;
    if stok.is_none() && layanan.is_none() {
        return Err(
            "Lembar Stok dan Layanan tidak ditemukan. Pakai template dari aplikasi ini.".into(),
        );
    }

    let mut berkas = Berkas::default();
    if let Some(range) = &stok {
        let tabel = Tabel::baru(LEMBAR_STOK, NAMA_BARANG, &[SATUAN], range)?;
        baca_stok(&tabel, &mut berkas);
    }
    if let Some(range) = &layanan {
        let tabel = Tabel::baru(
            LEMBAR_LAYANAN,
            NAMA_LAYANAN,
            &[KATEGORI, SATUAN, HARGA_DASAR],
            range,
        )?;
        baca_layanan(&tabel, &mut berkas);
    }
    tolak_kembar(
        LEMBAR_STOK,
        berkas.stok.iter().map(|b| (b.baris, b.nama.as_str())),
        &mut berkas.galat,
    );
    tolak_kembar(
        LEMBAR_LAYANAN,
        berkas.layanan.iter().map(|b| (b.baris, b.nama.as_str())),
        &mut berkas.galat,
    );
    Ok(berkas)
}

/// Data yang sudah ada di aplikasi, dikelompokkan menurut nama.
struct DataLama {
    stok: HashMap<String, Vec<StockItem>>,
    layanan: HashMap<String, Vec<Service>>,
}

impl DataLama {
    fn muat(c: &Connection) -> Result<Self, String> {
        let mut stok: HashMap<String, Vec<StockItem>> = HashMap::new();
        for item in stock::stock_list_db(c)? {
            stok.entry(kunci(&item.name)).or_default().push(item);
        }
        let mut layanan: HashMap<String, Vec<Service>> = HashMap::new();
        for item in services::services_list_db(c, true)? {
            layanan.entry(kunci(&item.name)).or_default().push(item);
        }
        Ok(Self { stok, layanan })
    }
}

fn cocokkan(berkas: &Berkas, lama: &DataLama) -> Ringkasan {
    let mut r = Ringkasan {
        galat: berkas.galat.clone(),
        ..Ringkasan::default()
    };
    let mut hitung = |lembar, baris, nama: &str, jumlah: usize| match jumlah {
        0 => true,
        1 => false,
        n => {
            r.galat.push(GalatBaris {
                lembar,
                baris,
                pesan: format!(
                    "Ada {n} data bernama \"{nama}\" di aplikasi. Ubah salah satu namanya dulu."
                ),
            });
            false
        }
    };
    let baru_stok = berkas
        .stok
        .iter()
        .filter(|b| {
            let n = lama.stok.get(&kunci(&b.nama)).map_or(0, Vec::len);
            hitung(LEMBAR_STOK, b.baris, &b.nama, n)
        })
        .count();
    let baru_layanan = berkas
        .layanan
        .iter()
        .filter(|b| {
            let n = lama.layanan.get(&kunci(&b.nama)).map_or(0, Vec::len);
            hitung(LEMBAR_LAYANAN, b.baris, &b.nama, n)
        })
        .count();
    for b in &berkas.stok {
        let ada_jumlah = b.jumlah.is_some_and(|j| j > 0.0);
        match b.modal {
            _ if lama.stok.contains_key(&kunci(&b.nama)) => {}
            Some(_) if !ada_jumlah => r.galat.push(GalatBaris {
                lembar: LEMBAR_STOK,
                baris: b.baris,
                pesan: format!("{MODAL} diisi, tetapi {JUMLAH_STOK} belum."),
            }),
            None if ada_jumlah => r.tanpa_modal += 1,
            _ => {}
        }
    }
    r.stok_baru = baru_stok;
    r.stok_diperbarui = berkas.stok.len() - baru_stok;
    r.layanan_baru = baru_layanan;
    r.layanan_diperbarui = berkas.layanan.len() - baru_layanan;

    let di_berkas: HashSet<String> = berkas.stok.iter().map(|b| kunci(&b.nama)).collect();
    for b in &berkas.layanan {
        for (nama, _) in &b.bahan {
            let k = kunci(nama);
            let pesan = match lama.stok.get(&k).map_or(0, Vec::len) {
                0 if !di_berkas.contains(&k) => {
                    format!("Bahan \"{nama}\" tidak ada di lembar Stok maupun di aplikasi.")
                }
                // Bila nama kembar juga ada di lembar Stok, kesalahannya sudah dicatat di sana.
                n if n > 1 && !di_berkas.contains(&k) => format!(
                    "Ada {n} barang bernama \"{nama}\" di aplikasi. Ubah salah satu namanya dulu."
                ),
                _ => continue,
            };
            r.galat.push(GalatBaris {
                lembar: LEMBAR_LAYANAN,
                baris: b.baris,
                pesan,
            });
        }
    }
    r.galat.sort_by_key(|g| (g.lembar != LEMBAR_STOK, g.baris));
    r
}

/// Membandingkan isi berkas dengan basis data tanpa mengubah apa pun.
pub fn periksa(c: &Connection, berkas: &Berkas) -> Result<Ringkasan, String> {
    Ok(cocokkan(berkas, &DataLama::muat(c)?))
}

/// Menyimpan seluruh isi berkas dalam satu transaksi: semua masuk, atau tidak sama sekali.
///
/// Data bernama sama diperbarui. Jumlah stok dan modal yang sudah tercatat tidak disentuh, dan
/// kolom opsional yang kosong membiarkan nilai lama.
pub fn terapkan(c: &Connection, berkas: &Berkas) -> Result<Ringkasan, String> {
    let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut lama = DataLama::muat(&tx)?;
    let ringkasan = cocokkan(berkas, &lama);
    if !ringkasan.galat.is_empty() {
        return Err("Masih ada baris yang perlu diperbaiki. Periksa ulang berkas Excel.".into());
    }
    for b in &berkas.stok {
        let ada = lama.stok.get(&kunci(&b.nama)).and_then(|v| v.first());
        let jumlah = b.jumlah.unwrap_or(0.0);
        let total_cost = match b.modal {
            Some(m) if ada.is_none() => Some(modal::total_dari_satuan(m, jumlah)?),
            _ => None,
        };
        if let (Some(lama), Some(m)) = (ada, b.modal) {
            modal::lengkapi(&tx, &lama.id, m)?;
        }
        let tersimpan = stock::stock_save_db(
            &tx,
            StockItemInput {
                id: ada.map(|i| i.id.clone()),
                name: b.nama.clone(),
                unit: b.satuan.clone(),
                qty: jumlah,
                min_qty: b.minimum.or(ada.map(|i| i.min_qty)).unwrap_or(0.0),
                total_cost,
                ..Default::default()
            },
        )?;
        lama.stok.insert(kunci(&b.nama), vec![tersimpan]);
    }
    for b in &berkas.layanan {
        let ada = lama.layanan.get(&kunci(&b.nama)).and_then(|v| v.first());
        let tiers = match ada {
            Some(s) if b.grosir.is_empty() => s.tiers.clone(),
            _ => b
                .grosir
                .iter()
                .map(|(min_qty, price)| PriceTier {
                    id: String::new(),
                    min_qty: *min_qty,
                    price: *price,
                })
                .collect(),
        };
        let stock_usage = match ada {
            Some(s) if b.bahan.is_empty() => s.stock_usage.clone(),
            _ => b
                .bahan
                .iter()
                .map(|(nama, pakai)| {
                    lama.stok
                        .get(&kunci(nama))
                        .and_then(|v| v.first())
                        .map(|item| StockUsage {
                            id: String::new(),
                            stock_item_id: item.id.clone(),
                            qty_per_unit: *pakai,
                        })
                        .ok_or_else(|| format!("Bahan \"{nama}\" tidak ditemukan."))
                })
                .collect::<Result<_, _>>()?,
        };
        services::service_write(
            &tx,
            ServiceInput {
                id: ada.map(|s| s.id.clone()),
                name: b.nama.clone(),
                category: b.kategori.into(),
                unit: b.satuan.into(),
                price: b.harga,
                active: ada.is_none_or(|s| s.active),
                tiers,
                stock_usage,
            },
        )?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(ringkasan)
}

#[cfg(test)]
mod tests;
