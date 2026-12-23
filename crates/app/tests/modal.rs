//! Alur harga modal lewat layar: barang masuk dengan harga beli, penjualan, lalu laba di Laporan.

use std::time::Duration;

use fotocopy_app::format::today_local_iso;
use fotocopy_app::pages::{NavPage, on_enter_page};
use fotocopy_app::{AppState, app_with_temp_backend, backend::Backend};
use fotocopy_core::services::{ServiceInput, StockUsage};
use fotocopy_core::stock::StockItemInput;
use fotocopy_core::transactions::{CreateInput, InputItem};
use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};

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

fn ketik(rt: &mut Runtime<AppState>, key: &str, teks: &str) {
    klik(rt, key);
    for ch in teks.chars() {
        rt.key(KeyEvent {
            key: Key::Text(ch.to_string()),
            mods: Mods::default(),
        });
    }
    rt.frame(0.016);
}

fn terlihat(rt: &Runtime<AppState>, teks: &str) -> bool {
    rt.elements()
        .iter()
        .any(|e| e.text.as_deref().is_some_and(|t| t.contains(teks)))
}

fn barang(backend: &Backend, qty: f64, total_cost: Option<i64>) -> String {
    backend
        .stock_save(StockItemInput {
            name: "Pulpen".into(),
            unit: "pcs".into(),
            qty,
            total_cost,
            ..Default::default()
        })
        .unwrap()
        .id
}

fn layanan(backend: &Backend, stok: &str, price: i64) -> String {
    backend
        .service_save(ServiceInput {
            id: None,
            name: "Pulpen".into(),
            category: "atk".into(),
            unit: "pcs".into(),
            price,
            active: true,
            tiers: vec![],
            stock_usage: vec![StockUsage {
                id: String::new(),
                stock_item_id: stok.into(),
                qty_per_unit: 1.0,
            }],
        })
        .unwrap()
        .id
}

fn jual(backend: &Backend, layanan: &str, qty: i64) {
    backend
        .transaction_create(CreateInput {
            customer_name: None,
            note: None,
            payment_method: "tunai".into(),
            paid: 1_000_000,
            items: vec![InputItem {
                service_id: layanan.into(),
                qty,
            }],
            transfers: vec![],
        })
        .unwrap();
}

fn stok_siap(s: &AppState) -> bool {
    !s.stok.loading && !s.stok.items.is_empty()
}

#[test]
fn barang_lama_tetap_memakai_modal_lama() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Stok).unwrap();
    let mut rt = app.headless_runtime((1160.0, 900.0), Env::default());
    tunggu(&mut rt, |s| !s.stok.loading);

    // Barang baru: 10 pcs dengan total belanja 50.000, jadi modalnya 5.000.
    klik(&mut rt, "stok-add-btn");
    ketik(&mut rt, "stok-item-name", "Pulpen");
    rt.update(|s, _| {
        s.stok.item_unit = TextEdit::new("pcs");
        s.stok.item_qty = TextEdit::new("10");
    });
    ketik(&mut rt, "stok-item-total-cost", "50.000");
    assert!(terlihat(&rt, "Modal Rp 5.000 per pcs."));
    klik(&mut rt, "stok-item-save-btn");
    tunggu(&mut rt, |s| !s.stok.item_modal_open && stok_siap(s));
    let id = rt.state.stok.items[0].id.clone();
    assert_eq!(rt.state.stok.items[0].unit_cost, Some(5_000.0));

    // Beli lagi 10 pcs saat harga naik menjadi 6.000.
    klik(&mut rt, &format!("stok-act-mutasi-{id}"));
    rt.update(|s, _| s.stok.move_qty = TextEdit::new("10"));
    ketik(&mut rt, "stok-move-total-cost", "60000");
    assert!(terlihat(&rt, "Modal Rp 6.000 per pcs."));
    klik(&mut rt, "stok-move-save-btn");
    tunggu(&mut rt, |s| {
        !s.stok.move_modal_open && stok_siap(s) && s.stok.items[0].qty == 20.0
    });

    // Harga beli tidak ditanyakan saat barang keluar atau dikoreksi.
    klik(&mut rt, &format!("stok-act-mutasi-{id}"));
    klik(&mut rt, "stok-move-type-out");
    assert!(rt.find("stok-move-total-cost").is_none());
    rt.update(|s, _| s.stok.move_modal_open = false);
    rt.frame(1.0);

    // Dijual 12 pcs seharga 8.000: 10 barang lama untung 3.000, 2 barang baru untung 2.000.
    let pulpen = layanan(&backend, &id, 8_000);
    jual(&backend, &pulpen, 12);
    let hari = today_local_iso(None);
    let laporan = backend.report_range(&hari, &hari).unwrap();
    assert_eq!(laporan.revenue, 96_000);
    assert_eq!(laporan.cost, 62_000);
    assert_eq!(laporan.revenue - laporan.cost, 10 * 3_000 + 2 * 2_000);
    assert_eq!(laporan.cost_incomplete, 0);

    // Angka yang sama tampil di halaman Laporan, tanpa peringatan.
    rt.update(|s, tx| fotocopy_app::pages::navigate_to(s, NavPage::Laporan, tx));
    tunggu(&mut rt, |s| {
        s.laporan.range_loaded_once && !s.laporan.range_loading
    });
    assert!(rt.find("laporan-laba-card").is_some());
    assert!(terlihat(&rt, "Rp 62.000"));
    assert!(terlihat(&rt, "Rp 34.000"));
    assert!(rt.find("laporan-laba-belum-lengkap").is_none());
}

#[test]
fn modal_stok_lama_bisa_diisi_belakangan() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Laporan).unwrap();
    let id = barang(&backend, 10.0, None);
    let pulpen = layanan(&backend, &id, 7_000);
    jual(&backend, &pulpen, 4);
    let mut rt = app.headless_runtime((1160.0, 1400.0), Env::default());
    on_enter_page(&mut rt.state, NavPage::Laporan);
    tunggu(&mut rt, |s| {
        s.laporan.range_loaded_once && !s.laporan.range_loading
    });

    // Laba yang belum lengkap diberi peringatan dan tombolnya membuka barang yang dimaksud.
    assert!(rt.find("laporan-laba-belum-lengkap").is_some());
    klik(&mut rt, "laporan-laba-lengkapi");
    tunggu(&mut rt, stok_siap);
    assert_eq!(rt.state.active_page, NavPage::Stok);
    assert_eq!(rt.state.stok.filter, 3);
    assert!(rt.find("stok-modal-notice").is_some());

    klik(&mut rt, &format!("stok-act-ubah-{id}"));
    tunggu(&mut rt, |s| !s.stok.item_batches_loading);
    assert_eq!(rt.state.stok.item_batches.len(), 1);

    // Isian yang bukan angka ditolak tanpa menutup dialog.
    ketik(&mut rt, "stok-item-batch-0", "lima ribu");
    klik(&mut rt, "stok-item-save-btn");
    assert!(rt.state.stok.item_modal_open);
    assert!(rt.state.stok.item_form_error.is_some());

    rt.update(|s, _| s.stok.item_batches[0].cost = TextEdit::new("5.000"));
    rt.frame(0.016);
    klik(&mut rt, "stok-item-save-btn");
    tunggu(&mut rt, |s| {
        !s.stok.item_modal_open && stok_siap(s) && !s.stok.items[0].cost_missing
    });
    assert!(rt.find("stok-modal-notice").is_none());

    // Penjualan sebelum modal diisi ikut terhitung.
    let hari = today_local_iso(None);
    let laporan = backend.report_range(&hari, &hari).unwrap();
    assert_eq!((laporan.cost, laporan.cost_incomplete), (20_000, 0));
}

#[test]
fn total_harga_beli_butuh_jumlah_dan_angka() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Stok).unwrap();
    let id = barang(&backend, 5.0, Some(1_000));
    let mut rt = app.headless_runtime((1160.0, 900.0), Env::default());
    on_enter_page(&mut rt.state, NavPage::Stok);
    tunggu(&mut rt, stok_siap);

    klik(&mut rt, "stok-add-btn");
    rt.update(|s, _| {
        s.stok.item_name = TextEdit::new("Map");
        s.stok.item_unit = TextEdit::new("pcs");
    });
    ketik(&mut rt, "stok-item-total-cost", "9000");
    klik(&mut rt, "stok-item-save-btn");
    assert!(
        rt.state
            .stok
            .item_form_error
            .as_deref()
            .unwrap()
            .contains("Isi stok awal dulu")
    );
    rt.update(|s, _| s.stok.item_modal_open = false);
    rt.frame(1.0);

    klik(&mut rt, &format!("stok-act-mutasi-{id}"));
    rt.update(|s, _| s.stok.move_qty = TextEdit::new("3"));
    ketik(&mut rt, "stok-move-total-cost", "abc");
    klik(&mut rt, "stok-move-save-btn");
    assert!(rt.state.stok.move_invalid_cost);
    assert_eq!(backend.stock_list().unwrap()[0].qty, 5.0);
}
