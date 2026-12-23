//! Pembuat template Excel kosong untuk import.

use rust_xlsxwriter::{
    Color, DataValidation, DataValidationErrorStyle, DataValidationRule, Format, FormatAlign,
    FormatBorder, Formula, Workbook, Worksheet, XlsxError,
};

use super::*;

/// Baris isian yang sudah diberi garis dan pilihan. Baris sesudahnya tetap ikut terbaca.
const BARIS_ISIAN: u32 = 500;
const BARIS_KELOMPOK: u32 = 3;
const BARIS_JUDUL: u32 = 4;
const BARIS_AWAL: u32 = BARIS_JUDUL + 1;
const BARIS_AKHIR: u32 = BARIS_JUDUL + BARIS_ISIAN;

const BIRU: Color = Color::RGB(0x1D4ED8);
const BIRU_MUDA: Color = Color::RGB(0xEFF6FF);
const ABU: Color = Color::RGB(0xE2E6ED);
const ABU_MUDA: Color = Color::RGB(0xF4F5F7);
const GARIS: Color = Color::RGB(0xCBD2DD);
const TEKS: Color = Color::RGB(0x111827);
const TEKS_REDUP: Color = Color::RGB(0x4B5563);

#[derive(Clone, Copy, PartialEq)]
enum Isi {
    Teks,
    Uang,
    Angka,
}

struct Kolom {
    judul: &'static str,
    lebar: f64,
    wajib: bool,
    isi: Isi,
}

const fn kolom(judul: &'static str, lebar: f64, wajib: bool, isi: Isi) -> Kolom {
    Kolom {
        judul,
        lebar,
        wajib,
        isi,
    }
}

const KOLOM_STOK: [Kolom; 5] = [
    kolom(NAMA_BARANG, 36.0, true, Isi::Teks),
    kolom(SATUAN, 14.0, true, Isi::Teks),
    kolom(JUMLAH_STOK, 16.0, false, Isi::Angka),
    kolom(MODAL, 20.0, false, Isi::Angka),
    kolom(BATAS_MINIMUM, 18.0, false, Isi::Angka),
];

const KOLOM_LAYANAN: [Kolom; 18] = [
    kolom(NAMA_LAYANAN, 34.0, true, Isi::Teks),
    kolom(KATEGORI, 15.0, true, Isi::Teks),
    kolom(SATUAN, 12.0, true, Isi::Teks),
    kolom(HARGA_DASAR, 15.0, true, Isi::Uang),
    kolom(GROSIR[0].0, 17.0, false, Isi::Uang),
    kolom(GROSIR[0].1, 17.0, false, Isi::Uang),
    kolom(GROSIR[1].0, 17.0, false, Isi::Uang),
    kolom(GROSIR[1].1, 17.0, false, Isi::Uang),
    kolom(GROSIR[2].0, 17.0, false, Isi::Uang),
    kolom(GROSIR[2].1, 17.0, false, Isi::Uang),
    kolom(BAHAN[0].0, 28.0, false, Isi::Teks),
    kolom(BAHAN[0].1, 20.0, false, Isi::Angka),
    kolom(BAHAN[1].0, 28.0, false, Isi::Teks),
    kolom(BAHAN[1].1, 20.0, false, Isi::Angka),
    kolom(BAHAN[2].0, 28.0, false, Isi::Teks),
    kolom(BAHAN[2].1, 20.0, false, Isi::Angka),
    kolom(BAHAN[3].0, 28.0, false, Isi::Teks),
    kolom(BAHAN[3].1, 20.0, false, Isi::Angka),
];

fn dasar() -> Format {
    Format::new()
        .set_font_color(TEKS)
        .set_align(FormatAlign::VerticalCenter)
}

/// Teks rata kiri dan angka rata kanan, dengan jarak dari garis sel.
fn rata(f: Format, isi: Isi) -> Format {
    let arah = if isi == Isi::Teks {
        FormatAlign::Left
    } else {
        FormatAlign::Right
    };
    f.set_align(arah).set_indent(1)
}

fn format_judul(wajib: bool, isi: Isi) -> Format {
    let f = rata(dasar(), isi)
        .set_bold()
        .set_border(FormatBorder::Thin)
        .set_border_color(GARIS);
    if wajib {
        f.set_background_color(BIRU).set_font_color(Color::White)
    } else {
        f.set_background_color(ABU)
    }
}

fn format_isi(isi: Isi) -> Format {
    let f = rata(dasar(), isi)
        .set_border(FormatBorder::Thin)
        .set_border_color(ABU);
    match isi {
        Isi::Teks => f,
        Isi::Uang => f.set_num_format("#,##0"),
        // Format umum supaya pecahan seperti 0,5 terlihat apa adanya.
        Isi::Angka => f,
    }
}

fn pilihan(daftar: &[(&str, &str)], nama: &str) -> Result<DataValidation, XlsxError> {
    let label: Vec<&str> = daftar.iter().map(|(_, l)| *l).collect();
    DataValidation::new()
        .allow_list_strings(&label)?
        .set_error_title(format!("{nama} belum sesuai"))?
        .set_error_message("Pilih salah satu dari daftar yang muncul di sel ini.")
}

fn validasi_angka(kolom: &Kolom) -> Result<DataValidation, XlsxError> {
    let v = DataValidation::new();
    let v = if kolom.isi == Isi::Uang {
        v.allow_whole_number(DataValidationRule::GreaterThanOrEqualTo(0))
            .set_error_message("Isi angka bulat saja, tanpa Rp. Contoh: 1500")?
    } else {
        v.allow_decimal_number(DataValidationRule::GreaterThanOrEqualTo(0.0))
            .set_error_message("Isi angka 0 atau lebih. Contoh: 500")?
    };
    v.set_error_title(format!("{} belum sesuai", kolom.judul))
}

/// Judul, keterangan, kepala tabel, dan baris isian yang sama untuk kedua lembar.
fn siapkan(
    ws: &mut Worksheet,
    nama: &str,
    judul: &str,
    keterangan: &str,
    kolom: &[Kolom],
) -> Result<(), XlsxError> {
    ws.set_name(nama)?;
    ws.set_screen_gridlines(false);
    ws.set_tab_color(BIRU);
    ws.set_default_row_height(19);
    ws.set_row_height(0, 28)?;
    ws.write_with_format(0, 0, judul, &dasar().set_bold().set_font_size(16))?;
    ws.write_with_format(1, 0, keterangan, &dasar().set_font_color(TEKS_REDUP))?;
    ws.set_row_height(BARIS_JUDUL, 26)?;
    for (i, k) in kolom.iter().enumerate() {
        let i = i as u16;
        ws.set_column_width(i, k.lebar)?;
        let teks = if k.wajib {
            format!("{} *", k.judul)
        } else {
            k.judul.to_string()
        };
        ws.write_with_format(BARIS_JUDUL, i, teks, &format_judul(k.wajib, k.isi))?;
        let isi = format_isi(k.isi);
        for baris in BARIS_AWAL..=BARIS_AKHIR {
            ws.write_blank(baris, i, &isi)?;
        }
        if k.isi != Isi::Teks {
            ws.add_data_validation(BARIS_AWAL, i, BARIS_AKHIR, i, &validasi_angka(k)?)?;
        }
    }
    ws.set_landscape();
    ws.set_print_fit_to_pages(1, 0);
    ws.set_repeat_rows(BARIS_JUDUL, BARIS_JUDUL)?;
    Ok(())
}

fn lembar_stok() -> Result<Worksheet, XlsxError> {
    let mut ws = Worksheet::new();
    siapkan(
        &mut ws,
        LEMBAR_STOK,
        "Daftar stok barang",
        "Satu baris untuk satu barang. Kolom biru wajib diisi, kolom abu-abu boleh kosong.",
        &KOLOM_STOK,
    )?;
    ws.set_freeze_panes(BARIS_AWAL, 0)?;
    ws.set_selection(BARIS_AWAL, 0, BARIS_AWAL, 0)?;
    Ok(ws)
}

fn lembar_layanan() -> Result<Worksheet, XlsxError> {
    let mut ws = Worksheet::new();
    siapkan(
        &mut ws,
        LEMBAR_LAYANAN,
        "Daftar layanan dan harga",
        "Satu baris untuk satu layanan. Kolom biru wajib diisi, kolom abu-abu boleh kosong.",
        &KOLOM_LAYANAN,
    )?;
    let kelompok = |warna| {
        dasar()
            .set_bold()
            .set_align(FormatAlign::Center)
            .set_background_color(warna)
            .set_border(FormatBorder::Thin)
            .set_border_color(GARIS)
    };
    ws.set_row_height(BARIS_KELOMPOK, 22)?;
    ws.merge_range(
        BARIS_KELOMPOK,
        0,
        BARIS_KELOMPOK,
        3,
        "Data layanan",
        &kelompok(BIRU_MUDA),
    )?;
    ws.merge_range(
        BARIS_KELOMPOK,
        4,
        BARIS_KELOMPOK,
        9,
        "Harga grosir",
        &kelompok(ABU_MUDA),
    )?;
    ws.merge_range(
        BARIS_KELOMPOK,
        10,
        BARIS_KELOMPOK,
        KOLOM_LAYANAN.len() as u16 - 1,
        "Bahan dari stok yang terpakai",
        &kelompok(ABU_MUDA),
    )?;
    let kategori = pilihan(&DAFTAR_KATEGORI, KATEGORI)?;
    ws.add_data_validation(BARIS_AWAL, 1, BARIS_AKHIR, 1, &kategori)?;
    let satuan = pilihan(&DAFTAR_SATUAN, SATUAN)?;
    ws.add_data_validation(BARIS_AWAL, 2, BARIS_AKHIR, 2, &satuan)?;
    // Daftar diambil dari lembar Stok, tetapi nama barang yang sudah ada di aplikasi juga boleh.
    // OFFSET membatasi daftar pada baris yang terisi, supaya tidak penuh pilihan kosong.
    let (awal, akhir) = (BARIS_AWAL + 1, BARIS_AKHIR + 1);
    let bahan = DataValidation::new()
        .allow_list_formula(Formula::new(format!(
            "OFFSET({LEMBAR_STOK}!$A${awal},0,0,MAX(1,COUNTA({LEMBAR_STOK}!$A${awal}:$A${akhir})),1)"
        )))
        .set_error_style(DataValidationErrorStyle::Information)
        .show_error_message(false);
    for (nama, _) in BAHAN {
        let k = KOLOM_LAYANAN.iter().position(|k| k.judul == nama).unwrap() as u16;
        ws.add_data_validation(BARIS_AWAL, k, BARIS_AKHIR, k, &bahan)?;
    }
    ws.set_freeze_panes(BARIS_AWAL, 1)?;
    ws.set_selection(BARIS_AWAL, 0, BARIS_AWAL, 0)?;
    Ok(ws)
}

/// Tabel contoh di lembar Petunjuk. Mengembalikan baris kosong berikutnya.
fn contoh(
    ws: &mut Worksheet,
    mut baris: u32,
    judul: &str,
    kolom: &[(&str, bool)],
    isi: &[&[&str]],
) -> Result<u32, XlsxError> {
    ws.write_with_format(baris, 1, judul, &dasar().set_bold())?;
    baris += 1;
    ws.set_row_height(baris, 24)?;
    for (i, (nama, wajib)) in kolom.iter().enumerate() {
        let angka = isi.iter().any(|r| r[i].parse::<f64>().is_ok());
        let jenis = if angka { Isi::Angka } else { Isi::Teks };
        ws.write_with_format(baris, i as u16 + 1, *nama, &format_judul(*wajib, jenis))?;
    }
    for r in isi {
        baris += 1;
        for (i, nilai) in r.iter().enumerate() {
            let kolom = i as u16 + 1;
            match nilai.parse::<f64>() {
                Ok(angka) => {
                    ws.write_with_format(baris, kolom, angka, &format_isi(Isi::Uang))?;
                }
                Err(_) => {
                    ws.write_with_format(baris, kolom, *nilai, &format_isi(Isi::Teks))?;
                }
            }
        }
    }
    Ok(baris + 2)
}

fn lembar_petunjuk() -> Result<Worksheet, XlsxError> {
    let mut ws = Worksheet::new();
    ws.set_name("Petunjuk")?;
    ws.set_screen_gridlines(false);
    for (i, lebar) in [
        3.0, 26.0, 16.0, 16.0, 18.0, 18.0, 18.0, 24.0, 22.0, 24.0, 22.0,
    ]
    .into_iter()
    .enumerate()
    {
        ws.set_column_width(i as u16, lebar)?;
    }
    ws.set_row_height(0, 32)?;
    ws.write_with_format(
        0,
        1,
        "Template import stok dan layanan",
        &dasar().set_bold().set_font_size(18),
    )?;

    let sub = dasar().set_bold().set_font_size(13).set_font_color(BIRU);
    let isi = dasar();
    let tebal = dasar().set_bold();
    let mut b = 2;
    ws.write_with_format(b, 1, "Cara mengisi", &sub)?;
    for langkah in [
        "1. Isi barang di lembar Stok, lalu layanan di lembar Layanan. Boleh salah satu saja.",
        "2. Tulis angka tanpa titik dan tanpa Rp. Contoh: 2500, bukan 2.500.",
        "3. Simpan berkas ini. Formatnya tetap .xlsx.",
        "4. Di aplikasi, buka halaman Stok atau Layanan, klik Import Excel, lalu pilih berkas ini.",
        "5. Aplikasi memeriksa isinya dulu. Data baru tersimpan setelah Anda menekan tombol Import.",
    ] {
        b += 1;
        ws.write_with_format(b, 1, langkah, &isi)?;
    }

    b += 2;
    ws.write_with_format(b, 1, "Arti kolom", &sub)?;
    for (nama, arti) in [
        (
            JUMLAH_STOK,
            "Stok awal barang baru. Kosong dihitung 0. Barang yang sudah ada di aplikasi tidak berubah jumlahnya.",
        ),
        (
            MODAL,
            "Harga beli untuk satu satuan. Contoh: 500 lembar seharga 50000, isi 100. Dipakai untuk menghitung laba.",
        ),
        (
            BATAS_MINIMUM,
            "Aplikasi memberi tanda Menipis saat stok sama dengan atau di bawah angka ini.",
        ),
        (
            "Harga grosir",
            "Harga per satuan mulai jumlah tertentu. Contoh: mulai 50 lembar harganya 250.",
        ),
        (
            "Bahan",
            "Barang stok yang berkurang saat layanan terjual, sampai 4 bahan. Pilih dari daftar, atau ketik nama barang yang sudah ada di aplikasi.",
        ),
        (
            "Pakai per satuan",
            "Jumlah bahan untuk satu satuan layanan. Contoh: 1 lembar fotocopy memakai 1 lembar kertas. Kosong dihitung 1.",
        ),
    ] {
        b += 1;
        ws.write_with_format(b, 1, nama, &tebal)?;
        ws.write_with_format(b, 2, arti, &isi)?;
    }

    b += 2;
    ws.write_with_format(b, 1, "Kalau namanya sudah ada di aplikasi", &sub)?;
    for baris in [
        "Data lama diperbarui mengikuti Excel. Kolom opsional yang kosong tidak mengubah data lama.",
        "Kalau Bahan atau Harga grosir diisi, tulis semuanya. Isian lama untuk layanan itu diganti.",
        "Jumlah stok dan modal yang sudah tercatat tetap. Modal di Excel hanya mengisi yang masih kosong.",
        "Nama dianggap sama walau huruf besar kecilnya berbeda.",
    ] {
        b += 1;
        ws.write_with_format(b, 1, baris, &isi)?;
    }

    b += 2;
    ws.write_with_format(b, 1, "Contoh isian (tidak ikut diimport)", &sub)?;
    b = contoh(
        &mut ws,
        b + 1,
        "Lembar Stok",
        &[
            (NAMA_BARANG, true),
            (SATUAN, true),
            (JUMLAH_STOK, false),
            (MODAL, false),
            (BATAS_MINIMUM, false),
        ],
        &[
            &["Kertas HVS A4 70gr", "lembar", "2500", "100", "500"],
            &["Spiral kawat 12mm", "pcs", "40", "1500", "20"],
            &["Sampul mika A4", "lembar", "100", "1000", "25"],
        ],
    )?;
    contoh(
        &mut ws,
        b,
        "Lembar Layanan",
        &[
            (NAMA_LAYANAN, true),
            (KATEGORI, true),
            (SATUAN, true),
            (HARGA_DASAR, true),
            (GROSIR[0].0, false),
            (GROSIR[0].1, false),
            (BAHAN[0].0, false),
            (BAHAN[0].1, false),
            (BAHAN[1].0, false),
            (BAHAN[1].1, false),
        ],
        &[
            &[
                "Fotocopy A4 hitam putih",
                "Fotocopy",
                "Lembar",
                "300",
                "50",
                "250",
                "Kertas HVS A4 70gr",
                "1",
                "",
                "",
            ],
            &[
                "Jilid spiral",
                "Jilid",
                "Jilid",
                "12000",
                "",
                "",
                "Spiral kawat 12mm",
                "1",
                "Sampul mika A4",
                "1",
            ],
        ],
    )?;
    ws.set_landscape();
    ws.set_print_fit_to_pages(1, 1);
    Ok(ws)
}

fn buat() -> Result<Vec<u8>, XlsxError> {
    let mut buku = Workbook::new();
    buku.push_worksheet(lembar_petunjuk()?);
    buku.push_worksheet(lembar_stok()?);
    buku.push_worksheet(lembar_layanan()?);
    buku.save_to_buffer()
}

/// Template `.xlsx` siap simpan: lembar Petunjuk, Stok, dan Layanan.
pub fn template() -> Result<Vec<u8>, String> {
    buat().map_err(|e| format!("Gagal membuat template Excel: {e}"))
}
