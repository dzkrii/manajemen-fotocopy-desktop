use std::path::Path;
use std::time::Duration;

use fotocopy_core::services::{PriceTier as CoreTier, ServiceInput, StockUsage};
use fotocopy_core::stock::StockItemInput;
use fotocopy_core::transactions::Filter as TxFilter;
use rune::render::write_png;
use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::backend::Backend;
use crate::pages::NavPage;
use crate::theme::{ThemeId, ThemePreference};
use crate::{AppState, app_with_temp_backend, build_app};

#[track_caller]
fn wait_until(rt: &mut Runtime<AppState>, mut cond: impl FnMut(&AppState) -> bool) {
    for _ in 0..300 {
        rt.frame(0.016);
        if cond(&rt.state) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!(
        "timeout menunggu kondisi state Kasir: loading={}, services_loaded={}, services_len={}, load_error={:?}, submitting={}, submit_error={:?}, cart_len={}, last_success={}",
        rt.state.kasir.loading,
        rt.state.kasir.services_loaded,
        rt.state.kasir.services.len(),
        rt.state.kasir.load_error,
        rt.state.kasir.cart.submitting,
        rt.state.kasir.cart.submit_error,
        rt.state.kasir.cart.cart.len(),
        rt.state.kasir.cart.last_success.is_some(),
    );
}

fn click_key(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("elemen dengan key '{key}' harus ada"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn type_text(rt: &mut Runtime<AppState>, value: &str) {
    for ch in value.chars() {
        rt.key(KeyEvent {
            key: Key::Text(ch.to_string()),
            mods: Mods::default(),
        });
    }
    rt.frame(0.016);
}

fn suppress_startup_auto_backup(dir: &Path) {
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    // Penanda `auto-*` baru mencegah `Backend::startup` mengambil `BACKUP_LOCK` global
    // saat test Kasir berjalan paralel dengan test pencadangan di Pengaturan.
    std::fs::write(backups.join("auto-test-marker.db"), b"").unwrap();
}

fn seed_catalog(backend: &Backend) -> (String, String, String) {
    let kertas = backend
        .stock_save(StockItemInput {
            id: None,
            name: "Kertas A4 80gr".to_string(),
            unit: "lembar".to_string(),
            qty: 15.0,
            min_qty: 5.0,
            ..Default::default()
        })
        .unwrap();

    let fc_bw = backend
        .service_save(ServiceInput {
            id: None,
            name: "Fotocopy A4 Hitam Putih".to_string(),
            category: "fotocopy".to_string(),
            unit: "lembar".to_string(),
            price: 300,
            active: true,
            tiers: vec![
                CoreTier {
                    id: String::new(),
                    min_qty: 50,
                    price: 250,
                },
                CoreTier {
                    id: String::new(),
                    min_qty: 200,
                    price: 200,
                },
            ],
            stock_usage: vec![StockUsage {
                id: String::new(),
                stock_item_id: kertas.id.clone(),
                qty_per_unit: 1.0,
            }],
        })
        .unwrap();

    let print_warna = backend
        .service_save(ServiceInput {
            id: None,
            name: "Print Warna A4".to_string(),
            category: "print".to_string(),
            unit: "lembar".to_string(),
            price: 1500,
            active: true,
            tiers: vec![],
            stock_usage: vec![],
        })
        .unwrap();

    let jilid = backend
        .service_save(ServiceInput {
            id: None,
            name: "Jilid Lakban + Mika".to_string(),
            category: "jilid".to_string(),
            unit: "jilid".to_string(),
            price: 5000,
            active: true,
            tiers: vec![],
            stock_usage: vec![],
        })
        .unwrap();

    backend
        .service_save(ServiceInput {
            id: None,
            name: "Scan Dokumen PDF".to_string(),
            category: "scan".to_string(),
            unit: "file".to_string(),
            price: 2000,
            active: true,
            tiers: vec![],
            stock_usage: vec![],
        })
        .unwrap();

    backend
        .service_save(ServiceInput {
            id: None,
            name: "Laminating A4 / KTP".to_string(),
            category: "laminating".to_string(),
            unit: "lembar".to_string(),
            price: 4000,
            active: true,
            tiers: vec![],
            stock_usage: vec![],
        })
        .unwrap();

    backend
        .service_save(ServiceInput {
            id: None,
            name: "Map Plastik Kancing".to_string(),
            category: "atk".to_string(),
            unit: "pcs".to_string(),
            price: 3500,
            active: true,
            tiers: vec![],
            stock_usage: vec![],
        })
        .unwrap();

    // Layanan nonaktif tidak boleh tampil pada katalog kasir (`services_list(false)`).
    backend
        .service_save(ServiceInput {
            id: None,
            name: "Layanan Arsip Nonaktif".to_string(),
            category: "lainnya".to_string(),
            unit: "pcs".to_string(),
            price: 9000,
            active: false,
            tiers: vec![],
            stock_usage: vec![],
        })
        .unwrap();

    (fc_bw.id, print_warna.id, jilid.id)
}

#[test]
fn headless_kasir_katalog_tier_pencarian_alias_dan_bayar_sukses() {
    let dir = tempfile::tempdir().unwrap();
    suppress_startup_auto_backup(dir.path());
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
    let (fc_id, print_id, _jilid_id) = seed_catalog(&backend);

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 760.0), Env::default());
    rt.frame(0.0);

    wait_until(&mut rt, |s| s.kasir.services_loaded && !s.kasir.loading);
    assert_eq!(rt.state.kasir.services.len(), 6);
    assert!(rt.find(&format!("kasir-service-card-{fc_id}")).is_some());
    assert!(rt.find("kasir-cat-fotocopy").is_some());

    // Pencarian alias "fc a4 bw" dan "bw" menemukan "Fotocopy A4 Hitam Putih".
    rt.key(KeyEvent {
        key: Key::Text("/".to_string()),
        mods: Mods::default(),
    });
    rt.frame(0.016);
    type_text(&mut rt, "fc a4 bw");
    assert_eq!(rt.state.kasir.search_edit.text, "fc a4 bw");
    let filtered_ids: Vec<&str> = rt
        .state
        .kasir
        .filtered_services()
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(filtered_ids, vec![fc_id.as_str()]);

    // Tambah +10 via kartu, lalu hapus pencarian untuk memilih layanan lain.
    click_key(&mut rt, &format!("kasir-service-add10-{fc_id}"));
    assert_eq!(rt.state.kasir.cart.total_items(), 10);
    assert_eq!(rt.state.kasir.cart.total(), 3_000);

    // Tekan Escape saat search terisi -> bersihkan pencarian.
    click_key(&mut rt, "kasir-search");
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.016);
    assert!(rt.state.kasir.search_edit.text.is_empty());

    // Uji harga bertingkat: klik +50? Stok kertas hanya 15 lembar, jadi gunakan Print Warna +1
    // dan uji tier di keranjang dengan stok cukup pada Fotocopy (tambah 40 -> 50 lembar?
    // Tidak, nanti stok tidak cukup. Uji tier di keranjang dulu: +50 -> total qty 60 -> @ Rp 250).
    click_key(&mut rt, &format!("kasir-service-add50-{fc_id}"));
    assert_eq!(rt.state.kasir.cart.cart[0].qty, 60);
    assert_eq!(
        crate::kasir_logic::KasirCart::unit_price(&rt.state.kasir.cart.cart[0]),
        250
    );
    assert_eq!(rt.state.kasir.cart.total(), 15_000);

    // Kurangi kembali menjadi 10 agar lolos stok 15 lembar, lalu tambah Print Warna A4 (+2).
    rt.update(|s, _| s.kasir.update_qty(&fc_id, 10.0, true));
    rt.frame(0.016);
    click_key(&mut rt, &format!("kasir-service-card-{print_id}"));
    click_key(&mut rt, &format!("kasir-service-card-{print_id}"));
    assert_eq!(rt.state.kasir.cart.total(), 3_000 + 3_000);

    // Isi pelanggan & catatan opsional.
    click_key(&mut rt, "kasir-customer-toggle");
    click_key(&mut rt, "kasir-customer-name");
    type_text(&mut rt, "Budi");
    click_key(&mut rt, "kasir-note");
    type_text(&mut rt, "Ambil siang");
    assert_eq!(rt.state.kasir.cart.customer_name, "Budi");
    assert_eq!(rt.state.kasir.cart.note, "Ambil siang");

    // Pilih uang cepat 10rb -> kembalian Rp 4.000.
    click_key(&mut rt, "kasir-cash-10000");
    assert_eq!(rt.state.kasir.cart.paid(), 10_000);
    assert_eq!(rt.state.kasir.cart.change(), 4_000);
    assert!(rt.state.kasir.cart.can_submit());

    // Bayar dan pastikan modal sukses terbuka + transaksi tercatat di SQLite.
    click_key(&mut rt, "kasir-checkout-btn");
    wait_until(&mut rt, |s| {
        !s.kasir.cart.submitting && s.kasir.cart.last_success.is_some()
    });

    assert!(rt.state.kasir.cart.cart.is_empty());
    assert!(rt.find("kasir-success-head").is_some());
    assert!(rt.find("kasir-new-trx-btn").is_some());

    let trx_id = rt.state.kasir.cart.last_success.as_ref().unwrap().id.clone();
    let stored = backend.transaction_get(&trx_id).unwrap();
    assert_eq!(stored.total, 6_000);
    assert_eq!(stored.paid, 10_000);
    assert_eq!(stored.change, 4_000);
    assert_eq!(stored.customer_name.as_deref(), Some("Budi"));
    assert_eq!(stored.note.as_deref(), Some("Ambil siang"));
    assert_eq!(stored.items.as_ref().unwrap().len(), 2);

    // Tutup modal struk sukses.
    click_key(&mut rt, "kasir-new-trx-btn");
    assert!(rt.state.kasir.cart.last_success.is_none());
    assert!(rt.find("kasir-success-head").is_none());
}

#[test]
fn headless_kasir_menolak_bayar_kurang_dan_menjaga_keranjang_saat_stok_kurang() {
    let dir = tempfile::tempdir().unwrap();
    suppress_startup_auto_backup(dir.path());
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
    let (fc_id, _print_id, _jilid_id) = seed_catalog(&backend);

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 760.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| s.kasir.services_loaded);

    // Tambah 20 Fotocopy A4 (stok hanya 15 lembar; total 20 * 300 = 6.000).
    click_key(&mut rt, &format!("kasir-service-add10-{fc_id}"));
    click_key(&mut rt, &format!("kasir-service-add10-{fc_id}"));
    assert_eq!(rt.state.kasir.cart.total(), 6_000);

    // Bayar kurang (Rp 5.000 < Rp 6.000): tombol Bayar disabled dan Ctrl+Enter ditolak.
    click_key(&mut rt, "kasir-cash-5000");
    assert!(!rt.state.kasir.cart.can_submit());
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::CMD,
    });
    rt.frame(0.016);
    assert!(
        rt.state
            .kasir
            .cart
            .submit_error
            .as_deref()
            .is_some_and(|m| m.contains("Nominal bayar kurang"))
    );
    assert!(rt.find("kasir-submit-error").is_some());
    assert!(backend.transactions_list(TxFilter {
        date_from: None,
        date_to: None,
        status: None,
        limit: None,
    }).unwrap().is_empty());

    // Bayar cukup (Rp 10.000) via Ctrl+Enter -> backend gagal "Stok tidak cukup",
    // tampilkan galat dan keranjang TIDAK boleh kosong/tertutup.
    click_key(&mut rt, "kasir-cash-10000");
    assert!(rt.state.kasir.cart.can_submit());
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::CMD,
    });
    rt.frame(0.016);
    wait_until(&mut rt, |s| {
        !s.kasir.cart.submitting && s.kasir.cart.submit_error.is_some()
    });

    let err_msg = rt.state.kasir.cart.submit_error.as_deref().unwrap();
    assert!(
        err_msg.to_lowercase().contains("stok tidak cukup"),
        "galat stok tidak sesuai: {err_msg}"
    );
    assert_eq!(rt.state.kasir.cart.cart.len(), 1);
    assert_eq!(rt.state.kasir.cart.cart[0].qty, 20);
    assert!(rt.state.kasir.cart.last_success.is_none());
    assert!(!rt.state.toasts.is_empty());
    assert!(rt.find("kasir-submit-error").is_some());
}

#[test]
fn headless_kasir_pintasan_f2_metode_nontunai_kosongkan_dan_ukuran_kecil() {
    let dir = tempfile::tempdir().unwrap();
    suppress_startup_auto_backup(dir.path());
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Pengaturan).unwrap();
    let (fc_id, _print_id, jilid_id) = seed_catalog(&backend);

    let mut rt = app.headless_runtime_with_on_ready((960.0, 680.0), Env::default());
    rt.frame(0.0);

    // Dari halaman Pengaturan, tekan F2 -> pindah ke Kasir dan muat katalog.
    rt.key(KeyEvent {
        key: Key::Function(2),
        mods: Mods::default(),
    });
    rt.frame(0.016);
    assert_eq!(rt.state.active_page, NavPage::Kasir);
    wait_until(&mut rt, |s| s.kasir.services_loaded);

    // Filter kategori Jilid lalu kembali ke Semua.
    click_key(&mut rt, "kasir-cat-jilid");
    assert_eq!(rt.state.kasir.filtered_services().len(), 1);
    click_key(&mut rt, "kasir-cat-semua");
    assert_eq!(rt.state.kasir.filtered_services().len(), 6);

    // Tambah Jilid dan pilih QRIS -> nominal bayar otomatis menyamai total.
    click_key(&mut rt, &format!("kasir-service-card-{jilid_id}"));
    click_key(&mut rt, "kasir-pm-qris");
    assert_eq!(rt.state.kasir.cart.payment_method(), "qris");
    assert_eq!(rt.state.kasir.cart.paid(), 5_000);
    assert_eq!(rt.state.kasir.cart.change(), 0);
    assert!(rt.state.kasir.cart.can_submit());

    // Kosongkan keranjang lewat ConfirmDialog.
    click_key(&mut rt, &format!("kasir-service-card-{fc_id}"));
    assert_eq!(rt.state.kasir.cart.cart.len(), 2);
    click_key(&mut rt, "kasir-clear-btn");
    assert!(rt.state.kasir.confirm_clear_open);
    click_key(&mut rt, "kasir-confirm-clear-confirm");
    assert!(rt.state.kasir.cart.cart.is_empty());
    assert!(!rt.state.kasir.confirm_clear_open);
}

#[test]
fn headless_kasir_gagal_muat_katalog_menampilkan_error_banner_dan_coba_lagi() {
    let dir = tempfile::tempdir().unwrap();
    suppress_startup_auto_backup(dir.path());
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
    let (fc_id, _, _) = seed_catalog(&backend);

    {
        let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
        conn.execute("ALTER TABLE services RENAME TO services_bak", [])
            .unwrap();
    }

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 760.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| !s.kasir.loading && s.kasir.load_error.is_some());
    assert!(rt.find("kasir-load-error").is_some());
    assert!(rt.find("kasir-load-error-retry").is_some());

    {
        let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
        conn.execute("ALTER TABLE services_bak RENAME TO services", [])
            .unwrap();
    }

    click_key(&mut rt, "kasir-load-error-retry");
    wait_until(&mut rt, |s| !s.kasir.loading && s.kasir.services_loaded);
    assert!(rt.state.kasir.load_error.is_none());
    assert!(rt.find(&format!("kasir-service-card-{fc_id}")).is_some());
}

#[test]
fn headless_kasir_tata_letak_rapi_di_1160x760_dan_jendela_kecil() {
    for (w, h) in [(1160.0_f32, 760.0_f32), (980.0, 680.0), (780.0, 620.0)] {
        let dir = tempfile::tempdir().unwrap();
        suppress_startup_auto_backup(dir.path());
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
        let (fc_id, _, _) = seed_catalog(&backend);

        let mut rt = app.headless_runtime_with_on_ready((w, h), Env::default());
        rt.frame(0.0);
        wait_until(&mut rt, |s| s.kasir.services_loaded);

        assert!(rt.find("kasir-catalog-panel").is_some(), "catalog pada {w}x{h}");
        assert!(rt.find("kasir-struk-panel").is_some(), "struk pada {w}x{h}");
        assert!(rt.find("kasir-checkout-btn").is_some(), "tombol bayar pada {w}x{h}");
        assert!(rt.find(&format!("kasir-service-card-{fc_id}")).is_some());

        let (cx, cy) = rt.find("kasir-struk-panel").unwrap();
        assert!(cx > 0.0 && cx < w, "struk x={cx} di luar lebar {w}");
        if w >= 860.0 {
            assert!(cy > 0.0 && cy < h, "struk y={cy} di luar tinggi {h}");
        } else {
            assert!(cy > 0.0, "struk y={cy} harus positif saat ditumpuk vertikal");
        }
    }
}

#[test]
fn headless_kasir_transfer_saja_validasi_modal_dan_bayar_kurang() {
    let dir = tempfile::tempdir().unwrap();
    suppress_startup_auto_backup(dir.path());
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
    let _ = seed_catalog(&backend);

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 760.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| s.kasir.services_loaded);

    // Ubin Transfer / BRILink selalu tampil di etalase, tahan filter kategori, dan cocok kata kunci relevan.
    assert!(rt.find("kasir-transfer-tile").is_some());
    rt.click("kasir-cat-jilid");
    assert!(rt.find("kasir-transfer-tile").is_some());
    rt.click("kasir-cat-semua");

    rt.click("kasir-search");
    type_text(&mut rt, "brilink");
    assert!(rt.find("kasir-transfer-tile").is_some());
    rt.click("kasir-search");
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.016);
    rt.click("kasir-search");
    type_text(&mut rt, "fotocopy");
    assert!(rt.find("kasir-transfer-tile").is_none());
    rt.click("kasir-search");
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.016);
    assert!(rt.find("kasir-transfer-tile").is_some());

    // Buka modal tambah transfer.
    rt.click("kasir-transfer-tile");
    rt.frame(0.016);
    assert!(rt.state.kasir.transfer_modal.open);
    assert!(rt.find("kasir-transfer-modal-dialog").is_some());

    // Validasi nominal 0 ditolak.
    rt.click("kasir-transfer-save");
    rt.frame(0.016);
    assert!(rt.state.kasir.transfer_modal.open);
    assert!(
        rt.state
            .kasir
            .transfer_modal
            .error
            .as_deref()
            .is_some_and(|e| e.contains("lebih dari 0"))
    );
    assert!(rt.find("kasir-transfer-error").is_some());
    assert!(rt.state.kasir.cart.transfers.is_empty());

    // Validasi biaya admin negatif ditolak.
    rt.click("kasir-transfer-amount");
    type_text(&mut rt, "500000");
    rt.click("kasir-transfer-fee");
    type_text(&mut rt, "-500");
    rt.click("kasir-transfer-save");
    rt.frame(0.016);
    assert!(
        rt.state
            .kasir
            .transfer_modal
            .error
            .as_deref()
            .is_some_and(|e| e.contains("negatif"))
    );

    // Validasi catatan > 200 karakter ditolak.
    rt.update(|s, _| {
        s.kasir.transfer_modal.fee_raw = "5000".into();
        s.kasir.transfer_modal.fee_edit = rune::TextEdit::new("5000");
    });
    rt.frame(0.016);
    rt.click("kasir-transfer-note");
    type_text(&mut rt, &"x".repeat(201));
    rt.click("kasir-transfer-save");
    rt.frame(0.016);
    assert!(
        rt.state
            .kasir
            .transfer_modal
            .error
            .as_deref()
            .is_some_and(|e| e.contains("200"))
    );

    // Batal menutup tanpa menambah.
    rt.click("kasir-transfer-cancel");
    rt.frame(0.016);
    assert!(!rt.state.kasir.transfer_modal.open);
    assert!(rt.state.kasir.cart.transfers.is_empty());

    // Buka ulang dan uji tutup dengan Escape tanpa menambah.
    rt.click("kasir-transfer-tile");
    rt.frame(0.016);
    assert!(rt.state.kasir.transfer_modal.open);
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.016);
    assert!(!rt.state.kasir.transfer_modal.open);
    assert!(rt.state.kasir.cart.transfers.is_empty());

    // Buka ulang dan simpan transfer 500.000 + admin 5.000.
    rt.click("kasir-transfer-tile");
    rt.frame(0.016);
    rt.click("kasir-transfer-amount");
    type_text(&mut rt, "500000");
    rt.click("kasir-transfer-fee");
    type_text(&mut rt, "5000");
    rt.click("kasir-transfer-note");
    type_text(&mut rt, "BCA a.n. Budi");
    rt.click("kasir-transfer-save");
    rt.frame(0.016);

    assert!(!rt.state.kasir.transfer_modal.open);
    assert_eq!(rt.state.kasir.cart.transfers.len(), 1);
    assert_eq!(rt.state.kasir.cart.grand_total(), 505_000);
    assert_eq!(rt.state.kasir.cart.pass_through(), 500_000);
    assert!(rt.find("kasir-transfer-line-0").is_some());
    assert!(rt.find("kasir-total-transfer-note").is_some());
    assert!(rt.find("kasir-struk-empty").is_none());

    // Bayar kurang (500.000 < 505.000) ditolak.
    rt.click("kasir-paid-input");
    type_text(&mut rt, "500000");
    assert!(!rt.state.kasir.cart.can_submit());
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::CMD,
    });
    rt.frame(0.016);
    assert!(
        rt.state
            .kasir
            .cart
            .submit_error
            .as_deref()
            .is_some_and(|m| m.contains("Nominal bayar kurang"))
    );
    assert!(backend.transactions_list(TxFilter {
        date_from: None,
        date_to: None,
        status: None,
        limit: None,
    }).unwrap().is_empty());

    // Klik Uang pas -> 505.000, lalu bayar.
    rt.click("kasir-cash-pas");
    rt.frame(0.016);
    assert_eq!(rt.state.kasir.cart.paid(), 505_000);
    assert_eq!(rt.state.kasir.cart.change(), 0);
    assert!(rt.state.kasir.cart.can_submit());

    rt.click("kasir-checkout-btn");
    wait_until(&mut rt, |s| {
        !s.kasir.cart.submitting && s.kasir.cart.last_success.is_some()
    });

    assert!(rt.state.kasir.cart.cart.is_empty());
    assert!(rt.state.kasir.cart.transfers.is_empty());
    let trx_id = rt.state.kasir.cart.last_success.as_ref().unwrap().id.clone();
    let stored = backend.transaction_get(&trx_id).unwrap();
    assert_eq!(stored.total, 505_000);
    assert_eq!(stored.pass_through, 500_000);
    assert_eq!(stored.paid, 505_000);
    assert_eq!(stored.change, 0);
    assert!(stored.items.as_ref().unwrap().is_empty());
    let transfers = stored.transfers.as_ref().unwrap();
    assert_eq!(transfers.len(), 1);
    assert_eq!(transfers[0].kind, "transfer_bank");
    assert_eq!(transfers[0].amount, 500_000);
    assert_eq!(transfers[0].fee, 5_000);
    assert_eq!(transfers[0].note.as_deref(), Some("BCA a.n. Budi"));
}

#[test]
fn headless_kasir_campuran_fotocopy_transfer_ubah_hapus_kembalian_dan_kosongkan() {
    let dir = tempfile::tempdir().unwrap();
    suppress_startup_auto_backup(dir.path());
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
    let (fc_id, _print_id, _jilid_id) = seed_catalog(&backend);

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 760.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| s.kasir.services_loaded);

    // Tambah +10 Fotocopy A4 (10 x 300 = 3.000).
    rt.click(&format!("kasir-service-add10-{fc_id}"));
    rt.frame(0.016);
    assert_eq!(rt.state.kasir.cart.total(), 3_000);

    // Tambah entri transfer 1: Top Up E-Wallet 50.000 + admin 2.500.
    rt.click("kasir-transfer-tile");
    rt.frame(0.016);
    assert!(rt.state.kasir.transfer_modal.open);
    rt.click("kasir-transfer-kind-trigger");
    rt.frame(0.016);
    rt.click("kasir-transfer-kind-option-topup_ewallet");
    rt.frame(0.016);
    rt.click("kasir-transfer-amount");
    type_text(&mut rt, "50000");
    rt.click("kasir-transfer-fee");
    type_text(&mut rt, "2500");
    rt.click("kasir-transfer-note");
    type_text(&mut rt, "GoPay 08123456789");
    rt.click("kasir-transfer-save");
    rt.frame(0.016);
    assert!(!rt.state.kasir.transfer_modal.open);
    assert_eq!(rt.state.kasir.cart.transfers.len(), 1);

    // Tambah entri transfer 2: Tarik Tunai 100.000 + admin 3.000.
    rt.click("kasir-transfer-tile");
    rt.frame(0.016);
    rt.click("kasir-transfer-kind-trigger");
    rt.frame(0.016);
    rt.click("kasir-transfer-kind-option-tarik_tunai");
    rt.frame(0.016);
    rt.click("kasir-transfer-amount");
    type_text(&mut rt, "100000");
    rt.click("kasir-transfer-fee");
    type_text(&mut rt, "3000");
    rt.click("kasir-transfer-save");
    rt.frame(0.016);

    assert_eq!(rt.state.kasir.cart.transfers.len(), 2);
    assert_eq!(rt.state.kasir.cart.grand_total(), 3_000 + 52_500 + 103_000);

    // Ubah entri pertama via klik baris transfer di struk: jadi 80.000 + admin 3.000.
    rt.click("kasir-transfer-edit-0");
    rt.frame(0.016);
    assert!(rt.state.kasir.transfer_modal.open);
    assert_eq!(rt.state.kasir.transfer_modal.editing_index, Some(0));
    assert_eq!(rt.state.kasir.transfer_modal.kind, "topup_ewallet");
    rt.click("kasir-transfer-amount");
    rt.key(KeyEvent {
        key: Key::Text("a".to_string()),
        mods: Mods::CMD,
    });
    type_text(&mut rt, "80000");
    rt.click("kasir-transfer-fee");
    rt.key(KeyEvent {
        key: Key::Text("a".to_string()),
        mods: Mods::CMD,
    });
    type_text(&mut rt, "3000");
    rt.click("kasir-transfer-save");
    rt.frame(0.016);

    assert_eq!(rt.state.kasir.cart.transfers[0].amount, 80_000);
    assert_eq!(rt.state.kasir.cart.transfers[0].fee, 3_000);

    // Hapus entri kedua via tombol x.
    rt.click("kasir-transfer-remove-1");
    rt.frame(0.016);
    assert_eq!(rt.state.kasir.cart.transfers.len(), 1);
    assert_eq!(rt.state.kasir.cart.grand_total(), 86_000);
    assert_eq!(rt.state.kasir.cart.pass_through(), 80_000);

    // Bayar 100.000 -> kembalian 14.000.
    rt.click("kasir-cash-100000");
    rt.frame(0.016);
    assert_eq!(rt.state.kasir.cart.paid(), 100_000);
    assert_eq!(rt.state.kasir.cart.change(), 14_000);

    rt.click("kasir-checkout-btn");
    wait_until(&mut rt, |s| {
        !s.kasir.cart.submitting && s.kasir.cart.last_success.is_some()
    });

    let trx_id = rt.state.kasir.cart.last_success.as_ref().unwrap().id.clone();
    let stored = backend.transaction_get(&trx_id).unwrap();
    assert_eq!(stored.total, 86_000);
    assert_eq!(stored.pass_through, 80_000);
    assert_eq!(stored.paid, 100_000);
    assert_eq!(stored.change, 14_000);
    assert_eq!(stored.items.as_ref().unwrap().len(), 1);
    assert_eq!(stored.transfers.as_ref().unwrap().len(), 1);
    assert_eq!(stored.transfers.as_ref().unwrap()[0].kind, "topup_ewallet");

    // Tutup modal sukses, tambah 1 transfer saja lalu uji tombol Kosongkan.
    rt.click("kasir-new-trx-btn");
    rt.frame(0.016);
    rt.click("kasir-transfer-tile");
    rt.frame(0.016);
    rt.click("kasir-transfer-amount");
    type_text(&mut rt, "25000");
    rt.click("kasir-transfer-save");
    rt.frame(0.016);
    assert_eq!(rt.state.kasir.cart.transfers.len(), 1);

    rt.click("kasir-clear-btn");
    rt.frame(0.016);
    assert!(rt.state.kasir.confirm_clear_open);
    rt.click("kasir-confirm-clear-confirm");
    rt.frame(0.016);
    assert!(rt.state.kasir.cart.transfers.is_empty());
    assert!(rt.find("kasir-struk-empty").is_some());
}

fn capture_scene_sized_png(
    dir: &Path,
    filename: &str,
    size: (f32, f32),
    dark: bool,
    theme: ThemeId,
    setup: impl FnOnce(&mut AppState, &Backend),
) {
    let db_dir = tempfile::tempdir().unwrap();
    suppress_startup_auto_backup(db_dir.path());
    let (app, backend) = app_with_temp_backend(db_dir.path(), NavPage::Kasir).unwrap();
    let _ = seed_catalog(&backend);
    let services = backend.services_list(false).unwrap();

    let mut stepper = HeadlessStepper::new(
        app,
        HeadlessStepperConfig::default()
            .size(size.0, size.1)
            .dark(dark)
            .run_on_ready(false),
    )
    .expect("inisialisasi HeadlessStepper");

    stepper.update(|s, _| {
        s.theme_pref = ThemePreference::Theme(theme);
        s.kasir.services = services;
        s.kasir.services_loaded = true;
        setup(s, &backend);
    });
    let _ = stepper.step_frames(3).expect("step frames");
    let frame = stepper.read_rgba_buffer().expect("baca RGBA frame");
    write_png(&dir.join(filename), frame.width, frame.height, &frame.bytes)
        .expect("tulis PNG tangkapan layar");
}

fn capture_scene_png(
    dir: &Path,
    filename: &str,
    dark: bool,
    theme: ThemeId,
    setup: impl FnOnce(&mut AppState, &Backend),
) {
    capture_scene_sized_png(dir, filename, (1160.0, 760.0), dark, theme, setup);
}

#[test]
#[ignore = "hanya dijalankan manual untuk menghasilkan tangkapan layar headless fase 3 kasir"]
fn generate_kasir_fase3_screenshots() {
    let out_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/rune-spike/fase3-kasir");
    std::fs::create_dir_all(&out_dir).unwrap();

    // 1. Katalog terisi (tema terang)
    capture_scene_png(
        &out_dir,
        "katalog-terisi-terang.png",
        false,
        ThemeId::Terang,
        |_s, _| {},
    );

    // 2. Keranjang berisi + harga bertingkat aktif (tema terang)
    capture_scene_png(
        &out_dir,
        "keranjang-berisi-terang.png",
        false,
        ThemeId::Terang,
        |s, _| {
            let fc = s.kasir.services[0].clone();
            let print = s.kasir.services[4].clone();
            s.kasir.add_to_cart(fc, 60.0);
            s.kasir.add_to_cart(print, 4.0);
            s.kasir.set_quick_cash(50_000);
        },
    );

    // 3. Modal struk sukses (tema terang)
    capture_scene_png(
        &out_dir,
        "sukses-terang.png",
        false,
        ThemeId::Terang,
        |s, backend| {
            let print = s.kasir.services[4].clone();
            s.kasir.add_to_cart(print, 3.0);
            s.kasir.cart.customer_name = "Siti Aminah".to_string();
            s.kasir.set_quick_cash(10_000);
            let input = s.kasir.cart.create_input().unwrap();
            let trx = backend.transaction_create(input).unwrap();
            s.kasir.cart.record_success(trx);
            s.kasir.sync_all_edits_from_cart();
        },
    );

    // 4. Kondisi galat stok kurang (tema terang)
    capture_scene_png(
        &out_dir,
        "galat-terang.png",
        false,
        ThemeId::Terang,
        |s, _| {
            let fc = s.kasir.services[0].clone();
            s.kasir.add_to_cart(fc, 20.0);
            s.kasir.set_quick_cash(10_000);
            s.kasir.cart.submit_error =
                Some("Stok tidak cukup atau barang tidak ditemukan".to_string());
        },
    );

    // 5. Tema gelap (keranjang berisi)
    capture_scene_png(
        &out_dir,
        "keranjang-gelap.png",
        true,
        ThemeId::Gelap,
        |s, _| {
            let fc = s.kasir.services[0].clone();
            let jilid = s.kasir.services[1].clone();
            s.kasir.add_to_cart(fc, 50.0);
            s.kasir.add_to_cart(jilid, 1.0);
            s.kasir.set_quick_cash(20_000);
        },
    );
}

#[test]
#[ignore = "hanya dijalankan manual untuk menghasilkan tangkapan layar headless transfer kasir"]
fn render_kasir_transfer_screenshots() {
    let out_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/rune-spike/kasir-transfer");
    std::fs::create_dir_all(&out_dir).unwrap();

    let populate_modal = |s: &mut AppState| {
        s.kasir.open_add_transfer_modal();
        s.kasir.transfer_modal.kind = "transfer_bank".into();
        s.kasir.transfer_modal.amount_raw = "500000".into();
        s.kasir.transfer_modal.amount_edit = rune::TextEdit::new("500.000");
        s.kasir.transfer_modal.fee_raw = "5000".into();
        s.kasir.transfer_modal.fee_edit = rune::TextEdit::new("5.000");
        s.kasir.transfer_modal.note_edit = rune::TextEdit::new("BCA 1234567890 a.n. Budi Santoso");
    };

    let populate_mixed_cart = |s: &mut AppState| {
        let fc = s.kasir.services[0].clone();
        s.kasir.add_to_cart(fc, 20.0);
        s.kasir.add_transfer(crate::kasir_logic::TransferLine {
            kind: "transfer_bank".into(),
            amount: 500_000,
            fee: 5_000,
            note: Some("BCA 1234567890 a.n. Budi Santoso — pembayaran tagihan bulan Desember".into()),
        });
        s.kasir.add_transfer(crate::kasir_logic::TransferLine {
            kind: "topup_ewallet".into(),
            amount: 100_000,
            fee: 2_500,
            note: Some("GoPay 08123456789".into()),
        });
        s.kasir.set_quick_cash(620_000);
    };

    let populate_validation_error = |s: &mut AppState| {
        s.kasir.open_add_transfer_modal();
        s.kasir.transfer_modal.kind = "tarik_tunai".into();
        s.kasir.transfer_modal.amount_raw = "0".into();
        s.kasir.transfer_modal.amount_edit = rune::TextEdit::new("0");
        s.kasir.transfer_modal.fee_raw = "-500".into();
        s.kasir.transfer_modal.fee_edit = rune::TextEdit::new("-500");
        s.kasir.save_transfer_modal();
    };

    for (tag, size) in [("1280", (1280.0_f32, 800.0_f32)), ("700", (700.0, 820.0))] {
        capture_scene_sized_png(
            &out_dir,
            &format!("etalase-{tag}.png"),
            size,
            false,
            ThemeId::Terang,
            |_s, _| {},
        );
        capture_scene_sized_png(
            &out_dir,
            &format!("modal-tambah-terang-{tag}.png"),
            size,
            false,
            ThemeId::Terang,
            |s, _| populate_modal(s),
        );
        capture_scene_sized_png(
            &out_dir,
            &format!("modal-tambah-gelap-{tag}.png"),
            size,
            true,
            ThemeId::Gelap,
            |s, _| populate_modal(s),
        );
        let struk_size = if tag == "700" { (700.0, 1240.0) } else { size };
        capture_scene_sized_png(
            &out_dir,
            &format!("struk-campuran-{tag}.png"),
            struk_size,
            false,
            ThemeId::Terang,
            |s, _| populate_mixed_cart(s),
        );
        capture_scene_sized_png(
            &out_dir,
            &format!("galat-validasi-{tag}.png"),
            size,
            false,
            ThemeId::Terang,
            |s, _| populate_validation_error(s),
        );
    }
}

#[allow(dead_code)]
fn _keep_build_app_imported() {
    let _ = build_app;
}
