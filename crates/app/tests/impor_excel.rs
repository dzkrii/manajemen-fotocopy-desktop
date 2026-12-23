//! Alur lengkap dialog "Import dari Excel": unduh template, periksa, perbaiki, simpan.

use std::path::Path;
use std::time::Duration;

use fotocopy_app::pages::NavPage;
use fotocopy_app::{AppState, app_with_temp_backend};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use rust_xlsxwriter::Workbook;

fn tulis(path: &Path, stok: &[(&str, &str, f64)], layanan: &[(&str, &str, f64)]) {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet().set_name("Stok").unwrap();
    for (k, judul) in ["Nama barang *", "Satuan *", "Jumlah stok"]
        .iter()
        .enumerate()
    {
        ws.write(0, k as u16, *judul).unwrap();
    }
    for (b, (nama, satuan, jumlah)) in stok.iter().enumerate() {
        let b = b as u32 + 1;
        ws.write(b, 0, *nama).unwrap();
        ws.write(b, 1, *satuan).unwrap();
        ws.write(b, 2, *jumlah).unwrap();
    }
    let ws = wb.add_worksheet().set_name("Layanan").unwrap();
    for (k, judul) in ["Nama layanan *", "Kategori *", "Satuan *", "Harga dasar *"]
        .iter()
        .enumerate()
    {
        ws.write(0, k as u16, *judul).unwrap();
    }
    for (b, (nama, kategori, harga)) in layanan.iter().enumerate() {
        let b = b as u32 + 1;
        ws.write(b, 0, *nama).unwrap();
        ws.write(b, 1, *kategori).unwrap();
        ws.write(b, 2, "Lembar").unwrap();
        ws.write(b, 3, *harga).unwrap();
    }
    wb.save(path).unwrap();
}

fn tunggu(rt: &mut Runtime<AppState>, siap: impl Fn(&AppState) -> bool) {
    for _ in 0..500 {
        rt.frame(0.016);
        if siap(&rt.state) {
            rt.frame(1.0);
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("keadaan yang ditunggu tidak tercapai");
}

fn klik(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("elemen {key} tidak ada"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0);
}

fn selesai(s: &AppState) -> bool {
    s.impor.kerja.is_none()
}

#[test]
fn alur_import_dari_template_sampai_tersimpan() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Stok).unwrap();
    let mut rt = app.headless_runtime((1160.0, 900.0), Env::default());
    tunggu(&mut rt, |s| !s.stok.loading);

    // Tombol di keadaan kosong membuka dialog; belum ada yang bisa disimpan.
    klik(&mut rt, "stok-empty-impor-btn");
    assert!(rt.state.impor.open);
    assert!(rt.find("impor-simpan").is_none());

    // Unduh template: berkas benar-benar tertulis dan bisa diperiksa.
    let template = dir.path().join("template");
    rt.state.impor.simpan_path_override = Some(template.clone());
    klik(&mut rt, "impor-template");
    tunggu(&mut rt, selesai);
    let template = template.with_extension("xlsx");
    assert!(template.exists());
    assert!(rt.find("impor-buka-template").is_some());
    rt.state.impor.pilih_path_override = Some(template);
    klik(&mut rt, "impor-pilih");
    tunggu(&mut rt, selesai);
    assert!(rt.find("impor-kosong").is_some());
    assert!(rt.find("impor-simpan").is_none());

    // Berkas bermasalah: galat tampil, tidak ada tombol simpan.
    let berkas = dir.path().join("data.xlsx");
    tulis(
        &berkas,
        &[("Kertas A4", "lembar", 500.0)],
        &[("Print", "Cetak", 500.0)],
    );
    rt.state.impor.pilih_path_override = Some(berkas.clone());
    klik(&mut rt, "impor-pilih");
    tunggu(&mut rt, selesai);
    assert!(rt.find("impor-galat").is_some());
    assert!(rt.find("impor-simpan").is_none());

    // Setelah diperbaiki di Excel, berkas yang sama cukup diperiksa ulang.
    tulis(
        &berkas,
        &[("Kertas A4", "lembar", 500.0), ("Spiral", "pcs", 40.0)],
        &[("Print", "Print", 500.0)],
    );
    klik(&mut rt, "impor-periksa-ulang");
    tunggu(&mut rt, selesai);
    assert!(rt.find("impor-siap").is_some());
    assert!(backend.stock_list().unwrap().is_empty());

    klik(&mut rt, "impor-simpan");
    tunggu(&mut rt, |s| {
        selesai(s) && !s.impor.open && s.stok.items.len() == 2
    });
    assert_eq!(backend.services_list(true).unwrap().len(), 1);
    assert_eq!(backend.backup_list().unwrap().len(), 1);

    // Import ulang memperbarui tanpa mengubah jumlah stok.
    tulis(&berkas, &[("kertas a4", "rim", 9.0)], &[]);
    klik(&mut rt, "stok-impor-btn");
    rt.state.impor.pilih_path_override = Some(berkas);
    klik(&mut rt, "impor-pilih");
    tunggu(&mut rt, selesai);
    klik(&mut rt, "impor-simpan");
    tunggu(&mut rt, |s| {
        !s.impor.open && s.stok.items.iter().any(|i| i.unit == "rim")
    });
    let kertas = backend
        .stock_list()
        .unwrap()
        .into_iter()
        .find(|i| i.unit == "rim")
        .unwrap();
    assert_eq!(kertas.qty, 500.0);
}

#[test]
fn berkas_rusak_dijelaskan_dan_escape_menutup_dialog() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app_with_temp_backend(dir.path(), NavPage::Layanan).unwrap();
    let mut rt = app.headless_runtime((760.0, 900.0), Env::default());
    tunggu(&mut rt, |s| !s.layanan.loading);
    klik(&mut rt, "layanan-impor");
    let rusak = dir.path().join("rusak.xlsx");
    std::fs::write(&rusak, "bukan excel").unwrap();
    rt.state.impor.pilih_path_override = Some(rusak);
    klik(&mut rt, "impor-pilih");
    tunggu(&mut rt, selesai);
    assert!(rt.find("impor-gagal").is_some());
    assert!(rt.find("impor-periksa-ulang").is_some());

    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(1.0);
    assert!(!rt.state.impor.open);
}
