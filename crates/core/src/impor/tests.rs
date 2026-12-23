use rust_xlsxwriter::Workbook;

use super::*;

fn buka() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    crate::db::initialize(&c).unwrap();
    c
}

/// Buku kerja dengan judul kolom lengkap; sel berawalan `#` ditulis sebagai angka.
fn buku(stok: &[&[&str]], layanan: &[&[&str]]) -> Vec<u8> {
    let judul_stok = [
        "Nama barang *",
        "Satuan *",
        JUMLAH_STOK,
        BATAS_MINIMUM,
        MODAL,
    ];
    let judul_layanan = [
        "Nama layanan *",
        "Kategori *",
        "Satuan *",
        "Harga dasar *",
        GROSIR[0].0,
        GROSIR[0].1,
        GROSIR[1].0,
        GROSIR[1].1,
        BAHAN[0].0,
        BAHAN[0].1,
        BAHAN[1].0,
        BAHAN[1].1,
        BAHAN[2].0,
        BAHAN[2].1,
        BAHAN[3].0,
        BAHAN[3].1,
    ];
    let mut wb = Workbook::new();
    for (nama, judul, isi) in [
        (LEMBAR_STOK, &judul_stok[..], stok),
        (LEMBAR_LAYANAN, &judul_layanan[..], layanan),
    ] {
        let ws = wb.add_worksheet();
        ws.set_name(nama).unwrap();
        ws.write(0, 0, "Judul lembar").unwrap();
        for (k, j) in judul.iter().enumerate() {
            ws.write(2, k as u16, *j).unwrap();
        }
        for (b, baris) in isi.iter().enumerate() {
            for (k, sel) in baris.iter().enumerate() {
                let (b, k) = (b as u32 + 3, k as u16);
                match sel.strip_prefix('#') {
                    Some(angka) => ws.write(b, k, angka.parse::<f64>().unwrap()).unwrap(),
                    None if sel.is_empty() => ws,
                    None => ws.write(b, k, *sel).unwrap(),
                };
            }
        }
    }
    wb.save_to_buffer().unwrap()
}

fn pesan(r: &Ringkasan) -> Vec<String> {
    r.galat
        .iter()
        .map(|g| format!("{} {}: {}", g.lembar, g.baris, g.pesan))
        .collect()
}

#[test]
fn angka_menerima_gaya_indonesia() {
    let t = |s: &str| angka(&Data::String(s.into()));
    assert_eq!(t("Rp 1.500"), Ok(Some(1500.0)));
    assert_eq!(t("Rp. 1.500.000"), Ok(Some(1_500_000.0)));
    assert_eq!(t("1.500"), Ok(Some(1500.0)));
    assert_eq!(t("1500,5"), Ok(Some(1500.5)));
    assert_eq!(t("1.500,25"), Ok(Some(1500.25)));
    assert_eq!(t("0.125"), Ok(Some(0.125)));
    assert_eq!(t("0,5"), Ok(Some(0.5)));
    assert_eq!(t("-1.500"), Ok(Some(-1500.0)));
    assert_eq!(t("1234.567"), Ok(Some(1234.567)));
    assert_eq!(t("  "), Ok(None));
    assert_eq!(t("lima"), Err(()));
    assert_eq!(t("1e5"), Err(()));
    assert_eq!(angka(&Data::Float(12.5)), Ok(Some(12.5)));
    assert_eq!(angka(&Data::Bool(true)), Err(()));
}

#[test]
fn template_kosong_terbaca_tanpa_data_dan_galat() {
    let berkas = baca(&template().unwrap()).unwrap();
    let r = periksa(&buka(), &berkas).unwrap();
    assert_eq!(r, Ringkasan::default());
}

#[test]
fn judul_template_dikenali_pembaca() {
    let bytes = template().unwrap();
    let mut wb: Xlsx<_> = Xlsx::new(Cursor::new(bytes.as_slice())).unwrap();
    assert_eq!(wb.sheet_names(), ["Petunjuk", LEMBAR_STOK, LEMBAR_LAYANAN]);
    let stok = wb.worksheet_range(LEMBAR_STOK).unwrap();
    let t = Tabel::baru(LEMBAR_STOK, NAMA_BARANG, &[], &stok).unwrap();
    for k in [NAMA_BARANG, SATUAN, JUMLAH_STOK, MODAL, BATAS_MINIMUM] {
        assert!(t.kolom.contains_key(&kunci(k)), "{k}");
    }
    let layanan = wb.worksheet_range(LEMBAR_LAYANAN).unwrap();
    let t = Tabel::baru(LEMBAR_LAYANAN, NAMA_LAYANAN, &[], &layanan).unwrap();
    let pasangan = GROSIR.iter().chain(&BAHAN).flat_map(|(a, b)| [*a, *b]);
    for k in [NAMA_LAYANAN, KATEGORI, SATUAN, HARGA_DASAR]
        .into_iter()
        .chain(pasangan)
    {
        assert!(t.kolom.contains_key(&kunci(k)), "{k}");
    }
}

#[test]
fn import_baru_menyimpan_stok_tier_dan_bahan() {
    let c = buka();
    let bytes = buku(
        &[
            &["Kertas A4", "lembar", "#2500", "#500"],
            &["Spiral", "pcs", "", ""],
        ],
        &[&[
            "Fotocopy A4",
            "Fotocopy",
            "Lembar",
            "Rp 300",
            "#50",
            "#250",
            "",
            "",
            "kertas  a4",
            "",
        ]],
    );
    let berkas = baca(&bytes).unwrap();
    let r = periksa(&c, &berkas).unwrap();
    assert_eq!((r.stok_baru, r.layanan_baru, r.total()), (2, 1, 3));
    assert!(stock::stock_list_db(&c).unwrap().is_empty());

    assert_eq!(terapkan(&c, &berkas).unwrap(), r);
    let stok = stock::stock_list_db(&c).unwrap();
    let kertas = stok.iter().find(|s| s.name == "Kertas A4").unwrap();
    assert_eq!((kertas.qty, kertas.min_qty), (2500.0, 500.0));
    let layanan = services::services_list_db(&c, true).unwrap();
    assert_eq!(layanan.len(), 1);
    let l = &layanan[0];
    assert_eq!(
        (l.category.as_str(), l.unit.as_str(), l.price, l.active),
        ("fotocopy", "lembar", 300, true)
    );
    assert_eq!((l.tiers[0].min_qty, l.tiers[0].price), (50, 250));
    assert_eq!(l.stock_usage[0].stock_item_id, kertas.id);
    assert_eq!(l.stock_usage[0].qty_per_unit, 1.0);
}

#[test]
fn layanan_dengan_empat_bahan_tersimpan_lengkap() {
    let c = buka();
    let bahan = ["Spiral", "Mika", "Karton", "Lakban"];
    let stok = bahan.map(|b| [b, "pcs", "#10", ""]);
    let stok: Vec<&[&str]> = stok.iter().map(|b| &b[..]).collect();
    let bytes = buku(
        &stok,
        &[&[
            "Jilid spiral",
            "Jilid",
            "Jilid",
            "#12000",
            "",
            "",
            "",
            "",
            "Spiral",
            "#1",
            "Mika",
            "#1",
            "Karton",
            "",
            "Lakban",
            "0,05",
        ]],
    );
    let berkas = baca(&bytes).unwrap();
    assert_eq!(pesan(&periksa(&c, &berkas).unwrap()), Vec::<String>::new());
    terapkan(&c, &berkas).unwrap();
    let barang = stock::stock_list_db(&c).unwrap();
    let l = &services::services_list_db(&c, true).unwrap()[0];
    for (nama, pakai) in bahan.into_iter().zip([1.0, 1.0, 1.0, 0.05]) {
        let id = &barang.iter().find(|b| b.name == nama).unwrap().id;
        let u = l.stock_usage.iter().find(|u| &u.stock_item_id == id);
        assert_eq!(u.map(|u| u.qty_per_unit), Some(pakai), "{nama}");
    }
}

#[test]
fn import_ulang_memperbarui_tanpa_mengubah_jumlah_stok() {
    let c = buka();
    let awal = buku(
        &[&["Kertas A4", "lembar", "#100", "#20"]],
        &[&[
            "Print",
            "Print",
            "Lembar",
            "#500",
            "#10",
            "#400",
            "",
            "",
            "Kertas A4",
            "#2",
        ]],
    );
    terapkan(&c, &baca(&awal).unwrap()).unwrap();
    let id = stock::stock_list_db(&c).unwrap()[0].id.clone();
    c.execute("UPDATE stock_items SET qty=70", []).unwrap();
    c.execute("UPDATE services SET active=0", []).unwrap();

    let ulang = buku(
        &[&["KERTAS a4", "rim", "#999", ""]],
        &[&["print", "Print", "Pcs", "#600"]],
    );
    let berkas = baca(&ulang).unwrap();
    let r = periksa(&c, &berkas).unwrap();
    assert_eq!((r.stok_diperbarui, r.layanan_diperbarui), (1, 1));
    terapkan(&c, &berkas).unwrap();

    let stok = stock::stock_list_db(&c).unwrap();
    assert_eq!(stok.len(), 1);
    assert_eq!(stok[0].id, id);
    assert_eq!((stok[0].qty, stok[0].min_qty), (70.0, 20.0));
    assert_eq!(stok[0].unit, "rim");
    let l = &services::services_list_db(&c, true).unwrap()[0];
    assert_eq!((l.price, l.active), (600, false));
    assert_eq!((l.tiers[0].min_qty, l.tiers[0].price), (10, 400));
    assert_eq!(l.stock_usage[0].qty_per_unit, 2.0);
}

#[test]
fn galat_menunjuk_baris_excel_dan_membatalkan_semuanya() {
    let c = buka();
    let bytes = buku(
        &[
            &["Kertas", "lembar", "#10"],
            &["", "pcs", "banyak"],
            &["kertas", "rim", "#-1"],
            &["KERTAS", "rim"],
        ],
        &[
            &["Jilid", "Penjilidan", "Jilid", "#5000.5"],
            &["Scan", "Scan", "File", "#1000", "#1", "#900"],
            &["Cetak", "Print", "Lembar", "", "#10"],
            &[
                "Foto", "Print", "Lembar", "#1000", "", "", "", "", "Tinta", "#1",
            ],
        ],
    );
    let berkas = baca(&bytes).unwrap();
    let r = periksa(&c, &berkas).unwrap();
    assert_eq!(
        pesan(&r),
        [
            "Stok 5: Nama barang belum diisi.",
            "Stok 5: Jumlah stok \"banyak\" bukan angka.",
            "Stok 6: Jumlah stok tidak boleh kurang dari 0.",
            "Stok 7: \"KERTAS\" sudah ada di baris 4. Hapus salah satunya.",
            "Layanan 4: Kategori \"Penjilidan\" tidak dikenal. Pilih Fotocopy, Print, Scan, Jilid, Laminating, ATK, Lainnya.",
            "Layanan 4: Harga dasar harus angka bulat.",
            "Layanan 5: Mulai jumlah 1 minimal 2.",
            "Layanan 6: Harga dasar belum diisi.",
            "Layanan 6: Harga grosir 1 belum diisi.",
            "Layanan 7: Bahan \"Tinta\" tidak ada di lembar Stok maupun di aplikasi.",
        ]
    );
    assert!(terapkan(&c, &berkas).is_err());
    assert!(stock::stock_list_db(&c).unwrap().is_empty());
}

#[test]
fn kegagalan_di_tengah_import_tidak_menyisakan_data() {
    let c = buka();
    c.execute_batch(
        "CREATE TRIGGER gagal BEFORE INSERT ON services BEGIN SELECT RAISE(ABORT, 'uji'); END;",
    )
    .unwrap();
    let bytes = buku(
        &[&["Kertas", "lembar", "#10"]],
        &[&["Print", "Print", "Lembar", "#500"]],
    );
    assert!(terapkan(&c, &baca(&bytes).unwrap()).is_err());
    assert!(stock::stock_list_db(&c).unwrap().is_empty());
}

#[test]
fn nama_ganda_di_aplikasi_ditolak() {
    let c = buka();
    for _ in 0..2 {
        stock::stock_save_db(
            &c,
            StockItemInput {
                id: None,
                name: "Kertas".into(),
                unit: "lembar".into(),
                qty: 1.0,
                min_qty: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
    }
    let berkas = baca(&buku(&[&["Kertas", "lembar"]], &[])).unwrap();
    assert_eq!(
        pesan(&periksa(&c, &berkas).unwrap()),
        ["Stok 4: Ada 2 data bernama \"Kertas\" di aplikasi. Ubah salah satu namanya dulu."]
    );
}

#[test]
fn berkas_yang_salah_dijelaskan() {
    assert!(baca(b"bukan excel").unwrap_err().contains(".xlsx"));
    let mut wb = Workbook::new();
    wb.add_worksheet();
    let e = baca(&wb.save_to_buffer().unwrap()).unwrap_err();
    assert!(e.contains("Lembar Stok dan Layanan tidak ditemukan"), "{e}");
    let mut wb = Workbook::new();
    wb.add_worksheet().set_name(LEMBAR_STOK).unwrap();
    let e = baca(&wb.save_to_buffer().unwrap()).unwrap_err();
    assert!(e.contains("Judul kolom \"Nama barang\""), "{e}");
}

#[test]
fn modal_dari_excel_mengisi_yang_kosong_saja() {
    let c = buka();
    let awal = buku(
        &[
            &["Kertas", "lembar", "#500", "", "#94.5"],
            &["Spiral", "pcs", "#40"],
        ],
        &[],
    );
    let berkas = baca(&awal).unwrap();
    assert_eq!(periksa(&c, &berkas).unwrap().tanpa_modal, 1);
    terapkan(&c, &berkas).unwrap();
    let modal = |nama: &str| {
        let semua = stock::stock_list_db(&c).unwrap();
        let i = semua.into_iter().find(|i| i.name == nama).unwrap();
        (i.unit_cost, i.cost_missing)
    };
    assert_eq!(modal("Kertas"), (Some(94.5), false));
    assert_eq!(modal("Spiral"), (None, true));

    let ulang = buku(
        &[
            &["Kertas", "lembar", "", "", "#200"],
            &["Spiral", "pcs", "", "", "Rp 1.500"],
        ],
        &[],
    );
    terapkan(&c, &baca(&ulang).unwrap()).unwrap();
    assert_eq!(modal("Kertas"), (Some(94.5), false));
    assert_eq!(modal("Spiral"), (Some(1500.0), false));
}

#[test]
fn modal_tanpa_jumlah_pada_barang_baru_ditolak() {
    let berkas = baca(&buku(&[&["Kertas", "lembar", "", "", "#100"]], &[])).unwrap();
    assert_eq!(
        pesan(&periksa(&buka(), &berkas).unwrap()),
        ["Stok 4: Modal per satuan diisi, tetapi Jumlah stok belum."]
    );
}
