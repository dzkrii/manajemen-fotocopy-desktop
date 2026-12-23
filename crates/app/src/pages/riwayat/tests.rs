use std::sync::mpsc;
use std::time::Duration;

use fotocopy_core::db;
use fotocopy_core::services::{ServiceInput, StockUsage};
use fotocopy_core::stock::StockItemInput;
use fotocopy_core::transactions::{CreateInput, InputItem, Transaction, TransferInput};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use rune_kit::DateValue;

use super::{
    QuickRange, StatusFilter, SummaryMetrics, active_quick_range, apply_quick_range,
    load_transactions, on_status_filter_changed, range_summary_value, split_note_and_void_reason,
    transfer_kind_label,
};
use crate::backend::{Backend, UiError};
use crate::pages::NavPage;
use crate::theme::{ThemeId, ThemePreference};
use crate::{AppState, app_ctx, app_with_temp_backend};

#[track_caller]
fn wait_until(rt: &mut Runtime<AppState>, mut cond: impl FnMut(&AppState) -> bool) {
    for _ in 0..350 {
        rt.frame(0.016);
        if cond(&rt.state) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!(
        "timeout menunggu kondisi state Riwayat: loading={}, loaded_once={}, load_error={:?}, trx_len={}, detail_open={}, detail_loading={}, detail_error={:?}, void_target={}, void_busy={}",
        rt.state.riwayat.loading,
        rt.state.riwayat.loaded_once,
        rt.state.riwayat.load_error,
        rt.state.riwayat.transactions.len(),
        rt.state.riwayat.detail_open,
        rt.state.riwayat.detail_loading,
        rt.state.riwayat.detail_error,
        rt.state.riwayat.void_target.is_some(),
        rt.state.riwayat.void_busy,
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

fn click_row(rt: &mut Runtime<AppState>, id: &str) {
    let r = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.role == "row" && e.key.as_deref() == Some(id))
        .unwrap_or_else(|| panic!("baris tabel dengan key '{id}' harus ada"))
        .rect;
    let (x, y) = (r[0] + 24.0, r[1] + r[3] * 0.5);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn seed_service_and_stock(backend: &Backend) -> (String, String) {
    let stock = backend
        .stock_save(StockItemInput {
            id: None,
            name: "Kertas A4 80gsm".to_string(),
            unit: "lembar".to_string(),
            qty: 100.0,
            min_qty: 10.0,
            ..Default::default()
        })
        .unwrap();
    let service = backend
        .service_save(ServiceInput {
            id: None,
            name: "Fotocopy A4 BW".to_string(),
            category: "fotocopy".to_string(),
            unit: "lembar".to_string(),
            price: 500,
            active: true,
            tiers: vec![],
            stock_usage: vec![StockUsage {
                id: String::new(),
                stock_item_id: stock.id.clone(),
                qty_per_unit: 2.0,
            }],
        })
        .unwrap();
    (stock.id, service.id)
}

fn dummy_trx(id: &str, total: i64, status: &str) -> Transaction {
    Transaction {
            pass_through: 0,
            transfers: None,
        id: id.to_string(),
        number: format!("TRX-20260615-{id}"),
        total,
        paid: total,
        change: 0,
        payment_method: "tunai".to_string(),
        customer_name: Some("Pelanggan".to_string()),
        note: None,
        status: status.to_string(),
        created_at: "2026-06-15T06:00:00Z".to_string(),
        updated_at: "2026-06-15T06:00:00Z".to_string(),
        items: None,
    }
}

/// Mengubah `created_at` transaksi ke jam 06:00 pada tanggal lokal `ymd` menggunakan `local_day_bounds`
/// agar filter tanggal tetap deterministik di zona waktu apa pun (termasuk CI UTC).
fn set_tx_local_date(db_dir: &std::path::Path, tx_id: &str, ymd: &str) {
    let (start_utc, _) = db::local_day_bounds(ymd).unwrap();
    let start_dt = chrono::DateTime::parse_from_rfc3339(&start_utc).unwrap();
    let stamp = (start_dt + chrono::Duration::hours(6))
        .with_timezone(&chrono::Utc)
        .to_rfc3339();
    let conn = rusqlite::Connection::open(db_dir.join("fotocopy.db")).unwrap();
    conn.execute(
        "UPDATE transactions SET created_at=?1, updated_at=?1 WHERE id=?2",
        rusqlite::params![stamp, tx_id],
    )
    .unwrap();
}

#[test]
fn ringkasan_omzet_hanya_menghitung_transaksi_selesai() {
    let list = vec![
        dummy_trx("0001", 15_000, "selesai"),
        dummy_trx("0002", 25_000, "batal"),
        dummy_trx("0003", 10_000, "selesai"),
    ];
    let summary = SummaryMetrics::compute(&list);
    assert_eq!(summary.total_count, 3);
    assert_eq!(summary.completed_count, 2);
    assert_eq!(summary.void_count, 1);
    assert_eq!(summary.revenue, 25_000);
}

#[test]
fn split_note_memisahkan_catatan_dan_alasan_batal() {
    assert_eq!(split_note_and_void_reason(None), (None, None));
    assert_eq!(
        split_note_and_void_reason(Some("Kertas tipis")),
        (Some("Kertas tipis"), None)
    );
    assert_eq!(
        split_note_and_void_reason(Some(" | Alasan batal: Salah cetak")),
        (None, Some("Salah cetak"))
    );
    assert_eq!(
        split_note_and_void_reason(Some("Jilid spiral | Alasan batal: Pelanggan batal")),
        (Some("Jilid spiral"), Some("Pelanggan batal"))
    );
}

#[test]
fn quick_range_dan_summary_rentang_memakai_nilai_tetap() {
    let fixed_today = DateValue::new(2026, 6, 15).unwrap();
    let seven_days_start = DateValue::new(2026, 6, 9).unwrap();
    let custom_start = DateValue::new(2026, 6, 1).unwrap();

    assert_eq!(
        active_quick_range(Some(fixed_today), Some(fixed_today), fixed_today),
        QuickRange::Today
    );
    assert_eq!(
        active_quick_range(Some(seven_days_start), Some(fixed_today), fixed_today),
        QuickRange::SevenDays
    );
    assert_eq!(
        active_quick_range(None, None, fixed_today),
        QuickRange::All
    );
    assert_eq!(
        active_quick_range(Some(custom_start), Some(fixed_today), fixed_today),
        QuickRange::Custom
    );
    assert_eq!(
        range_summary_value(Some(fixed_today), Some(fixed_today)),
        "Senin, 15 Juni 2026"
    );
    assert_eq!(
        range_summary_value(Some(custom_start), Some(fixed_today)),
        "1 Jun 2026 – 15 Jun 2026"
    );
    assert_eq!(range_summary_value(None, None), "Semua waktu");
}

#[test]
fn headless_riwayat_filter_tanggal_tetap_dan_status() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Riwayat).unwrap();
    let (_stock_id, service_id) = seed_service_and_stock(&backend);

    let trx_june = backend
        .transaction_create(CreateInput {
            transfers: vec![],
            customer_name: Some("Andi".to_string()),
            note: None,
            payment_method: "tunai".to_string(),
            paid: 5_000,
            items: vec![InputItem {
                service_id: service_id.clone(),
                qty: 10,
            }],
        })
        .unwrap();
    let trx_jan = backend
        .transaction_create(CreateInput {
            transfers: vec![],
            customer_name: Some("Budi".to_string()),
            note: None,
            payment_method: "qris".to_string(),
            paid: 2_500,
            items: vec![InputItem {
                service_id,
                qty: 5,
            }],
        })
        .unwrap();
    set_tx_local_date(dir.path(), &trx_june.id, "2026-06-15");
    set_tx_local_date(dir.path(), &trx_jan.id, "2026-01-10");
    backend
        .transaction_void(trx_jan.id.clone(), Some("Batal uji".to_string()))
        .unwrap();

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 900.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| s.riwayat.loaded_once && !s.riwayat.loading);

    // Filter ke tanggal tetap 2026-06-15 -> hanya trx_june yang muncul.
    let d_june = DateValue::new(2026, 6, 15).unwrap();
    rt.update(move |s, _| {
        s.riwayat.date_from.set_value(Some(d_june));
        s.riwayat.date_to.set_value(Some(d_june));
        load_transactions(s);
    });
    wait_until(&mut rt, |s| !s.riwayat.loading);
    assert_eq!(rt.state.riwayat.transactions.len(), 1);
    assert_eq!(rt.state.riwayat.transactions[0].id, trx_june.id);
    assert!(rt.find(&trx_june.id).is_some());

    // Rentang terbalik (dari > sampai) memunculkan galat validasi tanpa memanggil backend.
    let d_later = DateValue::new(2026, 6, 20).unwrap();
    rt.update(move |s, _| {
        s.riwayat.date_from.set_value(Some(d_later));
        s.riwayat.date_to.set_value(Some(d_june));
        load_transactions(s);
    });
    rt.frame(0.016);
    assert!(rt.state.riwayat.range_error.is_some());
    assert!(rt.find("riwayat-range-error").is_some());

    // Tekan preset "Semua" -> kedua transaksi muncul.
    click_key(&mut rt, "riwayat-range-all");
    wait_until(&mut rt, |s| {
        !s.riwayat.loading && s.riwayat.transactions.len() == 2
    });
    assert!(rt.state.riwayat.range_error.is_none());

    // Filter status via Select -> "Batal".
    click_key(&mut rt, "riwayat-status-select-trigger");
    click_key(&mut rt, "riwayat-status-select-option-batal");
    wait_until(&mut rt, |s| {
        !s.riwayat.loading
            && s.riwayat.status == StatusFilter::Batal
            && s.riwayat.transactions.len() == 1
    });
    assert_eq!(rt.state.riwayat.transactions[0].id, trx_jan.id);
    assert_eq!(
        SummaryMetrics::compute(&rt.state.riwayat.transactions).revenue,
        0
    );

    // Filter status -> "Selesai".
    click_key(&mut rt, "riwayat-status-select-trigger");
    click_key(&mut rt, "riwayat-status-select-option-selesai");
    wait_until(&mut rt, |s| {
        !s.riwayat.loading
            && s.riwayat.status == StatusFilter::Selesai
            && s.riwayat.transactions.len() == 1
    });
    assert_eq!(rt.state.riwayat.transactions[0].id, trx_june.id);
    assert_eq!(
        SummaryMetrics::compute(&rt.state.riwayat.transactions).revenue,
        5_000
    );
}

#[test]
fn headless_riwayat_detail_dan_batalkan_mengembalikan_stok() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Riwayat).unwrap();
    let (stock_id, service_id) = seed_service_and_stock(&backend);

    let trx = backend
        .transaction_create(CreateInput {
            transfers: vec![],
            customer_name: Some("Siti Aminah".to_string()),
            note: Some("Jilid rapi".to_string()),
            payment_method: "tunai".to_string(),
            paid: 10_000,
            items: vec![InputItem {
                service_id,
                qty: 10,
            }],
        })
        .unwrap();

    // Pastikan stok berkurang dari 100 menjadi 80 sebelum dibatalkan.
    let stock_before = backend
        .stock_list()
        .unwrap()
        .into_iter()
        .find(|s| s.id == stock_id)
        .unwrap();
    assert!((stock_before.qty - 80.0).abs() < f64::EPSILON);

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 900.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| {
        s.riwayat.loaded_once && !s.riwayat.loading && s.riwayat.transactions.len() == 1
    });

    // Klik baris transaksi untuk membuka modal detail.
    click_row(&mut rt, &trx.id);
    wait_until(&mut rt, |s| {
        s.riwayat.detail_open
            && !s.riwayat.detail_loading
            && s.riwayat.selected_detail.is_some()
    });
    let detail = rt.state.riwayat.selected_detail.as_ref().unwrap();
    assert_eq!(detail.total, 5_000);
    assert_eq!(detail.paid, 10_000);
    assert_eq!(detail.change, 5_000);
    assert_eq!(detail.items.as_ref().unwrap().len(), 1);
    assert_eq!(detail.items.as_ref().unwrap()[0].qty, 10);
    assert!(rt.find("riwayat-detail-items").is_some());
    assert!(rt.find("riwayat-detail-void-btn").is_some());

    // Klik "Batalkan transaksi" -> ConfirmDialog destruktif terbuka.
    click_key(&mut rt, "riwayat-detail-void-btn");
    assert!(rt.state.riwayat.void_target.is_some());
    assert!(rt.find("riwayat-confirm-void-reason").is_some());

    // Ketik alasan pembatalan lalu konfirmasi.
    click_key(&mut rt, "riwayat-confirm-void-reason");
    for ch in "Salah input jumlah".chars() {
        rt.key(KeyEvent {
            key: Key::Text(ch.to_string()),
            mods: Mods::default(),
        });
    }
    rt.frame(0.016);
    assert_eq!(rt.state.riwayat.void_reason.text, "Salah input jumlah");

    click_key(&mut rt, "riwayat-confirm-void-confirm");
    wait_until(&mut rt, |s| {
        !s.riwayat.void_busy
            && s.riwayat.void_target.is_none()
            && !s.riwayat.loading
            && s.riwayat
                .transactions
                .first()
                .is_some_and(|t| t.status == "batal")
    });

    // Toast tampil, stok kembali menjadi 100, status berubah, dan alasan tersimpan & tampil.
    assert!(!rt.state.toasts.is_empty());
    let stock_after = backend
        .stock_list()
        .unwrap()
        .into_iter()
        .find(|s| s.id == stock_id)
        .unwrap();
    assert!((stock_after.qty - 100.0).abs() < f64::EPSILON);

    let persisted = backend.transaction_get(&trx.id).unwrap();
    assert_eq!(persisted.status, "batal");
    assert_eq!(
        persisted.note.as_deref(),
        Some("Jilid rapi | Alasan batal: Salah input jumlah")
    );

    assert!(rt.find("riwayat-detail-void-reason").is_some());
    assert!(rt.find("riwayat-detail-void-btn").is_none());
    assert_eq!(
        SummaryMetrics::compute(&rt.state.riwayat.transactions).revenue,
        0
    );
}

#[test]
fn ringkasan_dan_label_transfer_riwayat() {
    let mut t_srv = dummy_trx("0001", 15_000, "selesai");
    t_srv.pass_through = 0;

    let mut t_mix = dummy_trx("0002", 215_000, "selesai");
    t_mix.pass_through = 200_000;

    let mut t_trf = dummy_trx("0003", 105_000, "selesai");
    t_trf.pass_through = 100_000;

    let mut t_void = dummy_trx("0004", 505_000, "batal");
    t_void.pass_through = 500_000;

    let summary = SummaryMetrics::compute(&[t_srv, t_mix, t_trf, t_void]);
    assert_eq!(summary.total_count, 4);
    assert_eq!(summary.completed_count, 3);
    assert_eq!(summary.void_count, 1);
    assert_eq!(summary.transfer_tx_count, 2);
    assert_eq!(summary.revenue, 35_000);

    assert_eq!(transfer_kind_label("transfer_bank"), "Transfer Bank");
    assert_eq!(transfer_kind_label("tarik_tunai"), "Tarik Tunai");
    assert_eq!(transfer_kind_label("topup_ewallet"), "Top Up E-Wallet");
    assert_eq!(transfer_kind_label("bayar_tagihan"), "Bayar Tagihan");
    assert_eq!(transfer_kind_label("lainnya"), "Lainnya");
}

#[test]
fn headless_riwayat_daftar_dan_detail_transaksi_transfer() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Riwayat).unwrap();
    let (_stock_id, service_id) = seed_service_and_stock(&backend);

    // 1. Transaksi campuran: layanan Rp 5.000 + 2 transfer (nominal Rp 250.000, admin Rp 7.500).
    let trx_mix = backend
        .transaction_create(CreateInput {
            customer_name: Some("Budi Transfer".to_string()),
            note: Some("Titip transfer".to_string()),
            payment_method: "tunai".to_string(),
            paid: 270_000,
            items: vec![InputItem {
                service_id: service_id.clone(),
                qty: 10,
            }],
            transfers: vec![
                TransferInput {
                    kind: "transfer_bank".to_string(),
                    amount: 200_000,
                    fee: 5_000,
                    note: Some("BCA an. Budi".to_string()),
                },
                TransferInput {
                    kind: "topup_ewallet".to_string(),
                    amount: 50_000,
                    fee: 2_500,
                    note: None,
                },
            ],
        })
        .unwrap();

    // 2. Transaksi transfer saja yang dibatalkan (tidak masuk omzet).
    let trx_void = backend
        .transaction_create(CreateInput {
            customer_name: Some("Citra Batal".to_string()),
            note: None,
            payment_method: "tunai".to_string(),
            paid: 103_000,
            items: vec![],
            transfers: vec![TransferInput {
                kind: "tarik_tunai".to_string(),
                amount: 100_000,
                fee: 3_000,
                note: Some("Salah nominal".to_string()),
            }],
        })
        .unwrap();

    // 3. Transaksi layanan biasa (tanpa transfer): Rp 2.000.
    let trx_plain = backend
        .transaction_create(CreateInput {
            customer_name: Some("Dina Biasa".to_string()),
            note: None,
            payment_method: "qris".to_string(),
            paid: 2_000,
            items: vec![InputItem {
                service_id,
                qty: 4,
            }],
            transfers: vec![],
        })
        .unwrap();

    set_tx_local_date(dir.path(), &trx_mix.id, "2026-06-15");
    set_tx_local_date(dir.path(), &trx_void.id, "2026-06-15");
    set_tx_local_date(dir.path(), &trx_plain.id, "2026-06-15");
    backend
        .transaction_void(trx_void.id.clone(), Some("Pelanggan batal".to_string()))
        .unwrap();

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 900.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| s.riwayat.loaded_once && !s.riwayat.loading);

    let d_june = DateValue::new(2026, 6, 15).unwrap();
    rt.update(move |s, _| {
        s.riwayat.date_from.set_value(Some(d_june));
        s.riwayat.date_to.set_value(Some(d_june));
        load_transactions(s);
    });
    wait_until(&mut rt, |s| {
        !s.riwayat.loading && s.riwayat.transactions.len() == 3
    });

    // Omzet periode hanya layanan + admin transaksi selesai: (5.000 + 7.500) + 2.000 = Rp 14.500.
    assert_eq!(
        SummaryMetrics::compute(&rt.state.riwayat.transactions).revenue,
        14_500
    );
    let tree_list = rt.accessibility_json().to_string();
    assert!(tree_list.contains("Rp 14.500"));
    assert!(rt.find(&format!("riwayat-transfer-badge-{}", trx_mix.id)).is_some());
    assert!(rt.find(&format!("riwayat-transfer-badge-{}", trx_void.id)).is_some());
    assert!(rt.find(&format!("riwayat-transfer-badge-{}", trx_plain.id)).is_none());
    assert!(rt.find(&format!("riwayat-row-revenue-{}", trx_mix.id)).is_some());
    assert!(rt.find(&format!("riwayat-row-revenue-{}", trx_plain.id)).is_none());
    assert!(tree_list.contains("Rp 262.500"));
    assert!(tree_list.contains("Pendapatan: Rp 12.500"));

    // Buka detail transaksi transfer campuran -> cek entri transfer & ringkasan rincian.
    click_row(&mut rt, &trx_mix.id);
    wait_until(&mut rt, |s| {
        s.riwayat.detail_open
            && !s.riwayat.detail_loading
            && s.riwayat.selected_detail.is_some()
    });
    assert!(rt.find("riwayat-detail-transfers").is_some());
    assert!(rt.find("riwayat-detail-items").is_some());
    assert!(rt.find("riwayat-detail-store-revenue").is_some());
    let detail_tree = rt.accessibility_json().to_string();
    for expected in [
        "Transfer Bank",
        "Top Up E-Wallet",
        "BCA an. Budi",
        "Subtotal layanan",
        "Nominal transfer (diteruskan)",
        "Biaya admin",
        "Total dibayar pelanggan",
        "Pendapatan toko",
        "Rp 250.000",
        "Rp 7.500",
        "Rp 262.500",
        "Rp 12.500",
    ] {
        assert!(
            detail_tree.contains(expected),
            "modal detail harus memuat teks '{expected}'"
        );
    }

    // Tutup lalu buka transaksi transfer batal -> status batal dan transfer sama-sama tampil.
    click_key(&mut rt, "riwayat-detail-close-btn");
    click_row(&mut rt, &trx_void.id);
    wait_until(&mut rt, |s| {
        s.riwayat.detail_open
            && !s.riwayat.detail_loading
            && s.riwayat
                .selected_detail
                .as_ref()
                .is_some_and(|d| d.id == trx_void.id)
    });
    assert!(rt.find("riwayat-detail-void-reason").is_some());
    assert!(rt.find("riwayat-detail-transfers").is_some());
    let void_tree = rt.accessibility_json().to_string();
    assert!(void_tree.contains("Tarik Tunai"));
    assert!(void_tree.contains("Pelanggan batal"));
}

#[test]
fn headless_riwayat_paginasi_dua_puluh_per_halaman() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Riwayat).unwrap();
    let (_stock_id, service_id) = seed_service_and_stock(&backend);

    for idx in 1..=25 {
        backend
            .transaction_create(CreateInput {
            transfers: vec![],
                customer_name: Some(format!("Pelanggan {idx:02}")),
                note: None,
                payment_method: "tunai".to_string(),
                paid: 500,
                items: vec![InputItem {
                    service_id: service_id.clone(),
                    qty: 1,
                }],
            })
            .unwrap();
    }

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 1400.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| {
        s.riwayat.loaded_once && !s.riwayat.loading && s.riwayat.transactions.len() == 25
    });

    assert_eq!(rt.state.riwayat.page, 1);
    assert!(rt.find("riwayat-pager").is_some());
    let first_id = rt.state.riwayat.transactions[0].id.clone();
    let page2_first_id = rt.state.riwayat.transactions[20].id.clone();
    assert!(rt.find(&first_id).is_some());
    assert!(rt.find(&page2_first_id).is_none());

    // Pindah ke halaman 2.
    click_key(&mut rt, "riwayat-pager-next");
    assert_eq!(rt.state.riwayat.page, 2);
    assert!(rt.find(&page2_first_id).is_some());
    assert!(rt.find(&first_id).is_none());

    // Kembali ke halaman 1.
    click_key(&mut rt, "riwayat-pager-prev");
    assert_eq!(rt.state.riwayat.page, 1);
    assert!(rt.find(&first_id).is_some());
}

#[test]
fn headless_riwayat_hasil_usang_filter_diabaikan() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Riwayat).unwrap();
    let (_stock_id, service_id) = seed_service_and_stock(&backend);

    let trx_real = backend
        .transaction_create(CreateInput {
            transfers: vec![],
            customer_name: Some("Nyata".to_string()),
            note: None,
            payment_method: "tunai".to_string(),
            paid: 1_000,
            items: vec![InputItem {
                service_id,
                qty: 2,
            }],
        })
        .unwrap();

    let mut rt = app.headless_runtime((1160.0, 900.0), Env::default());
    rt.frame(0.0);

    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();

    // Pekerjaan filter lama pada key "riwayat.list" ditahan sementara.
    rt.update(move |s, _| {
        s.riwayat.loading = true;
        let started = app_ctx::run_job(
            s,
            "riwayat.list",
            move |_| {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(vec![dummy_trx("usang-001", 999_000, "selesai")])
            },
            |s, _tx, res| {
                s.riwayat.loading = false;
                if let Ok(list) = res {
                    s.riwayat.transactions = list;
                    s.riwayat.loaded_once = true;
                }
                true
            },
        );
        assert!(started);
    });
    entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();

    // Perubahan filter cepat memanggil "riwayat.list" baru yang selesai duluan.
    rt.update(|s, _| {
        apply_quick_range(s, QuickRange::All);
        on_status_filter_changed(s, "selesai");
    });
    wait_until(&mut rt, |s| s.riwayat.loaded_once && !s.riwayat.loading);
    assert_eq!(rt.state.riwayat.transactions.len(), 1);
    assert_eq!(rt.state.riwayat.transactions[0].id, trx_real.id);

    // Lepaskan pekerjaan lama dan pastikan hasilnya dibuang oleh sequence guard.
    release_tx.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(60));
    rt.frame(0.016);
    assert_eq!(rt.state.riwayat.transactions.len(), 1);
    assert_eq!(rt.state.riwayat.transactions[0].id, trx_real.id);
}

#[test]
fn headless_riwayat_kosong_dan_galat_dengan_coba_lagi() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app_with_temp_backend(dir.path(), NavPage::Riwayat).unwrap();

    // Rusak tabel transactions sebelum on_ready memuatnya.
    {
        let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
        conn.execute("ALTER TABLE transactions RENAME TO transactions_bak", [])
            .unwrap();
    }

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 900.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| {
        !s.riwayat.loading && s.riwayat.load_error.is_some()
    });
    assert!(rt.find("riwayat-error").is_some());
    assert!(rt.find("riwayat-error-retry").is_some());

    // Pulihkan tabel lalu klik "Coba lagi" -> masuk ke keadaan kosong.
    {
        let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
        conn.execute("ALTER TABLE transactions_bak RENAME TO transactions", [])
            .unwrap();
    }
    click_key(&mut rt, "riwayat-error-retry");
    wait_until(&mut rt, |s| !s.riwayat.loading && s.riwayat.loaded_once);
    assert!(rt.state.riwayat.load_error.is_none());
    assert!(rt.find("riwayat-error").is_none());
    assert!(rt.find("riwayat-empty").is_some());
    assert!(rt.find("riwayat-empty-reset-btn").is_some());
}

#[test]
fn headless_riwayat_date_field_berlokalisasi_indonesia_dan_pilih_kalender() {
    let dir = tempfile::tempdir().unwrap();
    let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Riwayat).unwrap();
    let (_stock_id, service_id) = seed_service_and_stock(&backend);

    let trx = backend
        .transaction_create(CreateInput {
            transfers: vec![],
            customer_name: Some("Dewi".to_string()),
            note: None,
            payment_method: "transfer".to_string(),
            paid: 1_500,
            items: vec![InputItem {
                service_id,
                qty: 3,
            }],
        })
        .unwrap();
    set_tx_local_date(dir.path(), &trx.id, "2026-06-10");

    let mut rt = app.headless_runtime_with_on_ready((1160.0, 900.0), Env::default());
    rt.frame(0.0);
    wait_until(&mut rt, |s| s.riwayat.loaded_once && !s.riwayat.loading);

    // Tetapkan kedua DateField ke tanggal tetap 2026-06-15 lalu buka popover kalender Dari tanggal.
    let d15 = DateValue::new(2026, 6, 15).unwrap();
    rt.update(move |s, _| {
        s.riwayat.date_from.set_value(Some(d15));
        s.riwayat.date_to.set_value(Some(d15));
        load_transactions(s);
    });
    wait_until(&mut rt, |s| !s.riwayat.loading);
    assert!(rt.state.riwayat.transactions.is_empty());

    click_key(&mut rt, "riwayat-date-from-picker");
    assert!(rt.state.riwayat.date_from.is_picker_open());
    let a11y = rt.accessibility_json().to_string();
    assert!(a11y.contains("Juni 2026"));
    assert!(a11y.contains("Bulan sebelumnya"));
    assert!(a11y.contains("Rabu, 10 Juni 2026"));

    // Klik tanggal 10 Juni 2026 di kalender -> filter otomatis memuat transaksi 2026-06-10.
    click_key(&mut rt, "riwayat-date-from-calendar-day-2026-06-10");
    wait_until(&mut rt, |s| {
        !s.riwayat.loading && s.riwayat.transactions.len() == 1
    });
    assert_eq!(
        rt.state.riwayat.date_from.value(),
        DateValue::new(2026, 6, 10)
    );
    assert_eq!(rt.state.riwayat.transactions[0].id, trx.id);
}

fn sample_transactions_for_snapshot() -> Vec<Transaction> {
    let items = vec![
        fotocopy_core::transactions::Item {
            id: "itm-1".to_string(),
            transaction_id: "trx-001".to_string(),
            service_id: "srv-1".to_string(),
            name_snapshot: "Fotocopy A4 BW".to_string(),
            unit_snapshot: "lembar".to_string(),
            qty: 120,
            unit_price: 250,
            subtotal: 30_000,
        },
        fotocopy_core::transactions::Item {
            id: "itm-2".to_string(),
            transaction_id: "trx-001".to_string(),
            service_id: "srv-2".to_string(),
            name_snapshot: "Jilid Spiral Mika".to_string(),
            unit_snapshot: "jilid".to_string(),
            qty: 2,
            unit_price: 7_500,
            subtotal: 15_000,
        },
    ];
    vec![
        Transaction {
            pass_through: 0,
            transfers: None,
            id: "trx-001".to_string(),
            number: "TRX-20261217-0004".to_string(),
            total: 45_000,
            paid: 50_000,
            change: 5_000,
            payment_method: "tunai".to_string(),
            customer_name: Some("Budi Santoso".to_string()),
            note: Some("Jilid mika biru".to_string()),
            status: "selesai".to_string(),
            created_at: "2026-12-17T03:15:00Z".to_string(),
            updated_at: "2026-12-17T03:15:00Z".to_string(),
            items: Some(items),
        },
        Transaction {
            pass_through: 0,
            transfers: None,
            id: "trx-002".to_string(),
            number: "TRX-20261217-0003".to_string(),
            total: 18_000,
            paid: 18_000,
            change: 0,
            payment_method: "qris".to_string(),
            customer_name: Some("Siti Rahmawati".to_string()),
            note: None,
            status: "selesai".to_string(),
            created_at: "2026-12-17T02:40:00Z".to_string(),
            updated_at: "2026-12-17T02:40:00Z".to_string(),
            items: None,
        },
        Transaction {
            pass_through: 0,
            transfers: None,
            id: "trx-003".to_string(),
            number: "TRX-20261217-0002".to_string(),
            total: 12_000,
            paid: 12_000,
            change: 0,
            payment_method: "transfer".to_string(),
            customer_name: None,
            note: Some(" | Alasan batal: Salah input jumlah lembar".to_string()),
            status: "batal".to_string(),
            created_at: "2026-12-17T01:55:00Z".to_string(),
            updated_at: "2026-12-17T02:00:00Z".to_string(),
            items: None,
        },
    ]
}

fn save_snapshot_sized(
    out_dir: &std::path::Path,
    filename: &str,
    theme: ThemeId,
    size: (f32, f32),
    setup: impl FnOnce(&mut AppState) + 'static,
) {
    let app = crate::build_app(None, Some(NavPage::Riwayat));
    let mut stepper = app
        .headless_stepper(
            rune::tooling::HeadlessStepperConfig::default()
                .size(size.0, size.1)
                .scale(1.0),
        )
        .expect("headless stepper tersedia");
    stepper.update(move |s, _| {
        s.active_page = NavPage::Riwayat;
        s.theme_pref = ThemePreference::Theme(theme);
        let d = DateValue::new(2026, 12, 17).unwrap();
        s.riwayat.date_from.set_value(Some(d));
        s.riwayat.date_to.set_value(Some(d));
        s.riwayat.loaded_once = true;
        setup(s);
    });
    let _ = stepper.step_frames(3).expect("step frames");
    let (frame, _) = stepper.step_and_read_rgba().expect("read rgba");
    let png = rune::encode_png_rgba8(frame.width, frame.height, &frame.bytes)
        .expect("encode png berhasil");
    std::fs::write(out_dir.join(filename), png).expect("tulis file png");
    let _ = stepper.finish();
}

fn save_snapshot(
    out_dir: &std::path::Path,
    filename: &str,
    theme: ThemeId,
    setup: impl FnOnce(&mut AppState) + 'static,
) {
    save_snapshot_sized(out_dir, filename, theme, (1160.0, 820.0), setup);
}

fn sample_transfer_transactions_for_snapshot() -> Vec<Transaction> {
    use fotocopy_core::transactions::TransferEntry;
    let items = vec![
        fotocopy_core::transactions::Item {
            id: "itm-trf-1".to_string(),
            transaction_id: "trx-trf-001".to_string(),
            service_id: "srv-1".to_string(),
            name_snapshot: "Fotocopy A4 BW".to_string(),
            unit_snapshot: "lembar".to_string(),
            qty: 20,
            unit_price: 500,
            subtotal: 10_000,
        },
    ];
    let transfers = vec![
        TransferEntry {
            id: "trf-1".to_string(),
            transaction_id: "trx-trf-001".to_string(),
            kind: "transfer_bank".to_string(),
            amount: 250_000,
            fee: 5_000,
            note: Some("BCA an. Budi Santoso".to_string()),
        },
        TransferEntry {
            id: "trf-2".to_string(),
            transaction_id: "trx-trf-001".to_string(),
            kind: "topup_ewallet".to_string(),
            amount: 50_000,
            fee: 2_500,
            note: Some("GoPay 0812-3456-7890".to_string()),
        },
    ];
    vec![
        Transaction {
            id: "trx-trf-001".to_string(),
            number: "TRX-20261217-0005".to_string(),
            total: 317_500,
            pass_through: 300_000,
            paid: 320_000,
            change: 2_500,
            payment_method: "tunai".to_string(),
            customer_name: Some("Budi Santoso".to_string()),
            note: Some("Sekalian cetak nota".to_string()),
            status: "selesai".to_string(),
            created_at: "2026-12-17T03:45:00Z".to_string(),
            updated_at: "2026-12-17T03:45:00Z".to_string(),
            items: Some(items),
            transfers: Some(transfers),
        },
        Transaction {
            id: "trx-trf-002".to_string(),
            number: "TRX-20261217-0004".to_string(),
            total: 103_000,
            pass_through: 100_000,
            paid: 103_000,
            change: 0,
            payment_method: "qris".to_string(),
            customer_name: Some("Siti Rahmawati".to_string()),
            note: None,
            status: "selesai".to_string(),
            created_at: "2026-12-17T02:40:00Z".to_string(),
            updated_at: "2026-12-17T02:40:00Z".to_string(),
            items: Some(vec![]),
            transfers: Some(vec![TransferEntry {
                id: "trf-3".to_string(),
                transaction_id: "trx-trf-002".to_string(),
                kind: "tarik_tunai".to_string(),
                amount: 100_000,
                fee: 3_000,
                note: None,
            }]),
        },
        Transaction {
            id: "trx-trf-003".to_string(),
            number: "TRX-20261217-0003".to_string(),
            total: 18_000,
            pass_through: 0,
            paid: 20_000,
            change: 2_000,
            payment_method: "tunai".to_string(),
            customer_name: Some("Andi Wijaya".to_string()),
            note: None,
            status: "selesai".to_string(),
            created_at: "2026-12-17T02:10:00Z".to_string(),
            updated_at: "2026-12-17T02:10:00Z".to_string(),
            items: None,
            transfers: None,
        },
        Transaction {
            id: "trx-trf-004".to_string(),
            number: "TRX-20261217-0002".to_string(),
            total: 52_500,
            pass_through: 50_000,
            paid: 52_500,
            change: 0,
            payment_method: "transfer".to_string(),
            customer_name: None,
            note: Some(" | Alasan batal: Salah tujuan rekening".to_string()),
            status: "batal".to_string(),
            created_at: "2026-12-17T01:55:00Z".to_string(),
            updated_at: "2026-12-17T02:00:00Z".to_string(),
            items: None,
            transfers: None,
        },
    ]
}

#[test]
#[ignore = "menghasilkan tangkapan layar headless transfer Riwayat ke docs/rune-spike/transfer-riwayat-laporan"]
fn render_transfer_riwayat_screenshots() {
    let out_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/rune-spike/transfer-riwayat-laporan");
    std::fs::create_dir_all(&out_dir).unwrap();

    for (w, suffix) in [(1280.0_f32, "1280"), (700.0_f32, "700")] {
        save_snapshot_sized(
            &out_dir,
            &format!("riwayat-daftar-terang-{suffix}.png"),
            ThemeId::Terang,
            (w, 860.0),
            |s| {
                s.riwayat.transactions = sample_transfer_transactions_for_snapshot();
            },
        );
        save_snapshot_sized(
            &out_dir,
            &format!("riwayat-detail-terang-{suffix}.png"),
            ThemeId::Terang,
            (w, 860.0),
            |s| {
                let list = sample_transfer_transactions_for_snapshot();
                let detail = list[0].clone();
                s.riwayat.transactions = list;
                s.riwayat.selected_id = Some(detail.id.clone());
                s.riwayat.selected_detail = Some(detail);
                s.riwayat.detail_open = true;
            },
        );
    }

    save_snapshot_sized(
        &out_dir,
        "riwayat-detail-gelap-1280.png",
        ThemeId::Gelap,
        (1280.0, 860.0),
        |s| {
            let list = sample_transfer_transactions_for_snapshot();
            let detail = list[0].clone();
            s.riwayat.transactions = list;
            s.riwayat.selected_id = Some(detail.id.clone());
            s.riwayat.selected_detail = Some(detail);
            s.riwayat.detail_open = true;
        },
    );
}

#[test]
#[ignore = "menghasilkan tangkapan layar headless GPU ke docs/rune-spike/fase3-riwayat"]
fn render_fase3_screenshots() {
    let out_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/rune-spike/fase3-riwayat");
    std::fs::create_dir_all(&out_dir).unwrap();

    for (theme, suffix) in [(ThemeId::Terang, "terang"), (ThemeId::Gelap, "gelap")] {
        save_snapshot(&out_dir, &format!("daftar-{suffix}.png"), theme, |s| {
            s.riwayat.transactions = sample_transactions_for_snapshot();
        });
        save_snapshot(&out_dir, &format!("detail-{suffix}.png"), theme, |s| {
            let list = sample_transactions_for_snapshot();
            let detail = list[0].clone();
            s.riwayat.transactions = list;
            s.riwayat.selected_id = Some(detail.id.clone());
            s.riwayat.selected_detail = Some(detail);
            s.riwayat.detail_open = true;
        });
        save_snapshot(
            &out_dir,
            &format!("konfirmasi-batal-{suffix}.png"),
            theme,
            |s| {
                let list = sample_transactions_for_snapshot();
                let detail = list[0].clone();
                s.riwayat.transactions = list;
                s.riwayat.selected_id = Some(detail.id.clone());
                s.riwayat.selected_detail = Some(detail.clone());
                s.riwayat.detail_open = true;
                s.riwayat.void_target = Some(detail);
                s.riwayat.void_reason = rune::TextEdit::new("Salah input jumlah");
            },
        );
        save_snapshot(&out_dir, &format!("kosong-{suffix}.png"), theme, |s| {
            s.riwayat.transactions = Vec::new();
        });
        save_snapshot(&out_dir, &format!("galat-{suffix}.png"), theme, |s| {
            s.riwayat.transactions = Vec::new();
            s.riwayat.load_error = Some(UiError::from("database is locked".to_string()));
        });
    }
}
