//! Memastikan tombol dan teks tidak terpotong atau bertumpuk di berbagai lebar jendela.

use std::path::Path;
use std::time::Duration;

use fotocopy_app::pages::{NavPage, on_enter_page};
use fotocopy_app::{AppState, app_with_temp_backend};
use fotocopy_core::services::{ServiceInput, StockUsage};
use fotocopy_core::stock::StockItemInput;
use fotocopy_core::transactions::{CreateInput, InputItem, TransferInput};
use rune::runtime::ElementInfo;
use rune::{Env, Runtime};

const LEBAR: [f32; 9] = [
    760.0, 860.0, 900.0, 960.0, 980.0, 1024.0, 1080.0, 1160.0, 1366.0,
];

fn siapkan(dir: &Path, page: NavPage, lebar: f32) -> Runtime<AppState> {
    let (app, backend) = app_with_temp_backend(dir, page).unwrap();
    let mut bahan = Vec::new();
    for (name, unit, qty, total_cost) in [
        ("Kertas HVS A4 70gr", "lembar", 21_000.0, Some(1_984_500)),
        ("Spiral kawat 12mm", "pcs", 14.0, None),
        ("Lakban jilid hitam", "roll", 0.0, None),
    ] {
        let item = backend
            .stock_save(StockItemInput {
                id: None,
                name: name.into(),
                unit: unit.into(),
                qty,
                min_qty: 20.0,
                total_cost,
                ..Default::default()
            })
            .unwrap();
        bahan.push(item.id);
    }
    for (name, category, price) in [
        ("Fotocopy A4 hitam putih", "fotocopy", 300),
        ("Print warna A4", "print", 1_500),
        ("Jilid lakban + mika", "jilid", 5_000),
    ] {
        backend
            .service_save(ServiceInput {
                id: None,
                name: name.into(),
                category: category.into(),
                unit: "lembar".into(),
                price,
                active: true,
                tiers: vec![],
                // Dua bahan sekaligus supaya kartu laba terisi beserta peringatannya.
                stock_usage: bahan[..2]
                    .iter()
                    .zip([1.0, 0.001])
                    .map(|(id, qty_per_unit)| StockUsage {
                        id: String::new(),
                        stock_item_id: id.clone(),
                        qty_per_unit,
                    })
                    .collect(),
            })
            .unwrap();
    }
    let layanan = backend.services_list(false).unwrap();
    for (i, metode) in ["tunai", "transfer", "qris"].iter().enumerate() {
        backend
            .transaction_create(CreateInput {
                customer_name: Some("Budi Santoso".into()),
                note: None,
                payment_method: (*metode).into(),
                paid: 10_000_000,
                items: vec![InputItem {
                    service_id: layanan[i % layanan.len()].id.clone(),
                    qty: 1_250,
                }],
                transfers: vec![TransferInput {
                    kind: "transfer_bank".into(),
                    amount: 1_250_000,
                    fee: 5_000,
                    note: None,
                }],
            })
            .unwrap();
    }
    let mut rt = app.headless_runtime((lebar, 900.0), Env::default());
    on_enter_page(&mut rt.state, page);
    let siap = |s: &AppState| match page {
        NavPage::Stok => !s.stok.items.is_empty() && !s.stok.loading,
        NavPage::Laporan => s.laporan.range_loaded_once && !s.laporan.range_loading,
        NavPage::Layanan => !s.layanan.services.is_empty() && !s.layanan.loading,
        _ => true,
    };
    for _ in 0..500 {
        rt.frame(0.016);
        if siap(&rt.state) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(siap(&rt.state), "data halaman {page:?} tidak termuat");
    rt.frame(1.0);
    rt.frame(1.0);
    rt
}

fn klik(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("elemen {key} tidak ada"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0);
    rt.frame(1.0);
}

fn nama(e: &ElementInfo) -> String {
    e.accessible_name
        .clone()
        .or_else(|| e.text.clone())
        .or_else(|| e.key.clone())
        .unwrap_or_default()
}

fn di_dalam(anak: &ElementInfo, induk: &ElementInfo) -> bool {
    anak.path
        .strip_prefix(&induk.path)
        .is_some_and(|sisa| sisa.starts_with('/'))
}

/// Tombol yang tepi kanannya melewati salah satu induknya, jadi terlihat terpotong.
fn tombol_terpotong(rt: &Runtime<AppState>) -> Vec<String> {
    let semua = rt.elements();
    semua
        .iter()
        .filter(|e| e.role == "button")
        .filter_map(|e| {
            let kanan = e.rect[0] + e.rect[2];
            semua
                .iter()
                .filter(|p| di_dalam(e, p))
                .find(|p| kanan > p.rect[0] + p.rect[2] + 0.5)
                .map(|p| {
                    format!(
                        "{} (kanan {kanan:.0}, batas {:.0})",
                        nama(e),
                        p.rect[0] + p.rect[2]
                    )
                })
        })
        .collect()
}

/// Pasangan teks atau tombol yang saling menimpa di dalam elemen `key`.
fn teks_bertumpuk(rt: &Runtime<AppState>, key: &str) -> Vec<String> {
    let semua = rt.elements();
    let induk = semua
        .iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("elemen {key} tidak ada"));
    let teks: Vec<_> = semua
        .iter()
        .filter(|e| di_dalam(e, induk) && matches!(e.role, "text" | "button") && e.rect[2] > 0.0)
        // Panah gulir SegmentedControl selalu ada di pohon elemen meski tidak terlihat.
        .filter(|e| !nama(e).starts_with("overflow-"))
        .collect();
    let mut hasil = Vec::new();
    for (i, a) in teks.iter().enumerate() {
        for b in &teks[i + 1..] {
            if di_dalam(a, b) || di_dalam(b, a) {
                continue;
            }
            let x = (a.rect[0] + a.rect[2]).min(b.rect[0] + b.rect[2]) - a.rect[0].max(b.rect[0]);
            let y = (a.rect[1] + a.rect[3]).min(b.rect[1] + b.rect[3]) - a.rect[1].max(b.rect[1]);
            if x > 1.0 && y > 1.0 {
                hasil.push(format!("{:?} menimpa {:?}", nama(a), nama(b)));
            }
        }
    }
    hasil
}

/// Teks yang keluar dari kartu (`region`) tempatnya berada.
fn teks_meluber(rt: &Runtime<AppState>) -> Vec<String> {
    let semua = rt.elements();
    let kartu: Vec<_> = semua.iter().filter(|e| e.role == "region").collect();
    semua
        .iter()
        .filter(|e| e.role == "text")
        .filter(|e| {
            kartu
                .iter()
                .any(|p| di_dalam(e, p) && e.rect[0] + e.rect[2] > p.rect[0] + p.rect[2] + 0.5)
        })
        .map(|e| format!("{:?} keluar dari kartu", nama(e)))
        .collect()
}

#[test]
fn tombol_tidak_terpotong_di_semua_halaman() {
    let galat: Vec<String> = std::thread::scope(|sc| {
        let kerja: Vec<_> = NavPage::ALL
            .into_iter()
            .map(|page| {
                sc.spawn(move || {
                    let mut g = Vec::new();
                    for lebar in LEBAR {
                        let dir = tempfile::tempdir().unwrap();
                        let rt = siapkan(dir.path(), page, lebar);
                        for t in tombol_terpotong(&rt) {
                            g.push(format!("{page:?} {lebar}: {t}"));
                        }
                    }
                    g
                })
            })
            .collect();
        kerja.into_iter().flat_map(|k| k.join().unwrap()).collect()
    });
    assert!(galat.is_empty(), "\n{}", galat.join("\n"));
}

#[test]
fn kartu_laporan_tidak_bertumpuk() {
    let mut galat = Vec::new();
    for lebar in LEBAR {
        let dir = tempfile::tempdir().unwrap();
        let rt = siapkan(dir.path(), NavPage::Laporan, lebar);
        // Kotak teks ikut menyempit saat judul tertimpa tombol, jadi lebarnya diperiksa langsung.
        let judul = rt
            .elements()
            .into_iter()
            .find(|e| e.text.as_deref() == Some("Metode pembayaran"))
            .expect("judul kartu pembayaran");
        if judul.rect[2] < 145.0 {
            galat.push(format!("{lebar}: judul kartu hanya {:.0}px", judul.rect[2]));
        }
        for t in teks_meluber(&rt)
            .into_iter()
            .chain(teks_bertumpuk(&rt, "page-laporan"))
        {
            galat.push(format!("{lebar}: {t}"));
        }
    }
    assert!(galat.is_empty(), "\n{}", galat.join("\n"));
}

#[test]
fn dialog_layanan_menampilkan_tombol_hapus_utuh() {
    let mut galat = Vec::new();
    for lebar in LEBAR {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = siapkan(dir.path(), NavPage::Layanan, lebar);
        for key in ["layanan-add", "layanan-tier-add", "layanan-usage-add"] {
            klik(&mut rt, key);
        }
        let ada = rt
            .elements()
            .iter()
            .filter(|e| e.role == "button" && nama(e).starts_with("Hapus "))
            .count();
        assert!(
            ada >= 2,
            "tombol hapus tier dan pemakaian harus ada: {:?}",
            rt.elements()
                .iter()
                .filter(|e| e.role == "button")
                .map(nama)
                .collect::<Vec<_>>()
        );
        for t in tombol_terpotong(&rt) {
            galat.push(format!("{lebar}: {t}"));
        }
    }
    assert!(galat.is_empty(), "\n{}", galat.join("\n"));
}

#[test]
fn dialog_import_excel_muat_di_jendela_sempit() {
    for lebar in LEBAR {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = siapkan(dir.path(), NavPage::Stok, lebar);
        klik(&mut rt, "stok-impor-btn");
        assert!(rt.find("impor-pilih").is_some(), "{lebar}");
        let terpotong = tombol_terpotong(&rt);
        assert!(terpotong.is_empty(), "{lebar}: {terpotong:?}");
    }
}

#[test]
fn dialog_stok_dengan_harga_modal_muat() {
    let mut galat = Vec::new();
    for lebar in LEBAR {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = siapkan(dir.path(), NavPage::Stok, lebar);
        let id = rt.state.stok.items[0].id.clone();
        for (tombol, isian) in [
            ("stok-add-btn".to_string(), "stok-item-total-cost"),
            (format!("stok-act-mutasi-{id}"), "stok-move-total-cost"),
            (format!("stok-act-ubah-{id}"), "stok-item-batch-0"),
        ] {
            klik(&mut rt, &tombol);
            for _ in 0..500 {
                rt.frame(0.016);
                if !rt.state.stok.item_batches_loading {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            rt.frame(1.0);
            assert!(rt.find(isian).is_some(), "{lebar}: {isian} tidak ada");
            for t in tombol_terpotong(&rt) {
                galat.push(format!("{lebar} {isian}: {t}"));
            }
            rt.update(|s, _| {
                s.stok.item_modal_open = false;
                s.stok.move_modal_open = false;
            });
            rt.frame(1.0);
            rt.frame(1.0);
        }
    }
    assert!(galat.is_empty(), "\n{}", galat.join("\n"));
}
