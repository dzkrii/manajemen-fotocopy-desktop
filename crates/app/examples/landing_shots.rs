//! Merender tangkapan layar berisi data contoh untuk halaman unduhan (`landing/`).
//!
//! `cargo run -p fotocopy-app --example landing_shots -- <folder-keluaran>`
//!
//! Seluruh data dibuat di basis data sementara; data toko asli tidak pernah dibuka.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone, Utc};
use fotocopy_app::backend::Backend;
use fotocopy_app::kasir_logic::TransferLine;
use fotocopy_app::pages::NavPage;
use fotocopy_app::pages::stok::{MoveKind, open_move_with_type};
use fotocopy_app::theme::{ThemeId, ThemePreference};
use fotocopy_app::{AppState, app_with_temp_backend};
use fotocopy_core::backup::BackupFile;
use fotocopy_core::services::{PriceTier, Service, ServiceInput, StockUsage};
use fotocopy_core::settings::Settings;
use fotocopy_core::stock::{MoveInput, StockItem, StockItemInput};
use fotocopy_core::transactions::{CreateInput, Filter, InputItem, TransferInput};
use rune::TextEdit;
use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
use rune_kit::DateValue;

type Shot<'a> = (
    &'a str,
    NavPage,
    (f32, f32),
    Box<dyn Fn(&mut AppState, &Data)>,
);

struct Data {
    today: NaiveDate,
    services: Vec<Service>,
    stock: Vec<StockItem>,
}

impl Data {
    fn service(&self, name: &str) -> Service {
        self.services
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("layanan contoh '{name}' tidak ada"))
            .clone()
    }

    fn stock(&self, name: &str) -> StockItem {
        self.stock
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("stok contoh '{name}' tidak ada"))
            .clone()
    }
}

fn seed_catalog(b: &Backend) {
    let old = b.services_list(true).unwrap();
    for s in old {
        b.service_delete(s.id).unwrap();
    }
    for s in b.stock_list().unwrap() {
        b.stock_delete(s.id).unwrap();
    }
    for (name, unit, qty, min) in [
        ("Kertas HVS A4 70gr", "lembar", 21_000.0, 2_500.0),
        ("Kertas HVS F4 70gr", "lembar", 6_500.0, 2_000.0),
        ("Toner hitam", "botol", 3.0, 2.0),
        ("Spiral kawat 12mm", "pcs", 14.0, 20.0),
        ("Mika bening A4", "lembar", 180.0, 50.0),
        ("Plastik laminating F4", "lembar", 260.0, 100.0),
        ("Lakban jilid hitam", "roll", 0.0, 3.0),
        ("Map plastik kancing", "pcs", 48.0, 12.0),
    ] {
        b.stock_save(StockItemInput {
            id: None,
            name: name.into(),
            unit: unit.into(),
            qty,
            min_qty: min,
            ..Default::default()
        })
        .unwrap();
    }
    let a4 = b
        .stock_list()
        .unwrap()
        .into_iter()
        .find(|s| s.name.contains("A4 70"))
        .unwrap()
        .id;
    let tier = |min_qty, price| PriceTier {
        id: String::new(),
        min_qty,
        price,
    };
    type Baris = (
        &'static str,
        &'static str,
        &'static str,
        i64,
        Vec<PriceTier>,
        bool,
    );
    let rows: [Baris; 9] = [
        (
            "Fotocopy A4 hitam putih",
            "fotocopy",
            "lembar",
            300,
            vec![tier(50, 250), tier(200, 200)],
            true,
        ),
        (
            "Fotocopy F4 hitam putih",
            "fotocopy",
            "lembar",
            350,
            vec![tier(50, 300)],
            false,
        ),
        (
            "Print hitam putih A4",
            "print",
            "lembar",
            500,
            vec![tier(50, 400)],
            true,
        ),
        (
            "Print warna A4",
            "print",
            "lembar",
            1_500,
            vec![tier(20, 1_250)],
            true,
        ),
        (
            "Jilid lakban + mika",
            "jilid",
            "jilid",
            5_000,
            vec![],
            false,
        ),
        ("Jilid spiral", "jilid", "jilid", 12_000, vec![], false),
        (
            "Laminating F4",
            "laminating",
            "lembar",
            4_000,
            vec![tier(10, 3_500)],
            false,
        ),
        ("Scan dokumen PDF", "scan", "file", 2_000, vec![], false),
        ("Map plastik kancing", "atk", "pcs", 3_500, vec![], false),
    ];
    for (name, category, unit, price, tiers, uses_a4) in rows {
        b.service_save(ServiceInput {
            id: None,
            name: name.into(),
            category: category.into(),
            unit: unit.into(),
            price,
            active: true,
            tiers,
            stock_usage: if uses_a4 {
                vec![StockUsage {
                    id: String::new(),
                    stock_item_id: a4.clone(),
                    qty_per_unit: 1.0,
                }]
            } else {
                vec![]
            },
        })
        .unwrap();
    }
}

/// Dua pekan transaksi contoh, dibuat lewat jalur transaksi asli lalu digeser tanggalnya.
fn seed_transactions(b: &Backend, db: &Path, today: NaiveDate) {
    let services = b.services_list(false).unwrap();
    let id = |name: &str| services.iter().find(|s| s.name == name).unwrap().id.clone();
    let baskets: [&[(&str, i64)]; 8] = [
        &[("Fotocopy A4 hitam putih", 60)],
        &[("Print warna A4", 6), ("Jilid lakban + mika", 1)],
        &[("Fotocopy A4 hitam putih", 24), ("Laminating F4", 2)],
        &[("Print hitam putih A4", 35)],
        &[("Fotocopy F4 hitam putih", 80), ("Map plastik kancing", 2)],
        &[("Print hitam putih A4", 72), ("Jilid spiral", 2)],
        &[("Scan dokumen PDF", 4), ("Print warna A4", 3)],
        &[("Fotocopy A4 hitam putih", 210), ("Jilid lakban + mika", 3)],
    ];
    let names = [
        "Budi Santoso",
        "",
        "Siti Rahmawati",
        "",
        "",
        "Andi Wijaya",
        "",
        "Rina Lestari",
    ];
    let hours = [8, 9, 9, 10, 10, 10, 11, 11, 13, 14, 14, 15, 15, 16];
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut n = 0usize;
    for back in (0..14i64).rev() {
        let day = today - Duration::days(back);
        let base = match day.weekday().number_from_monday() {
            7 => 5,
            6 => 9,
            w => 9 + ((w as usize * 3 + back as usize) % 5),
        };
        // Pekan pembanding dibuat sedikit lebih sepi.
        let count = if back >= 7 { base * 2 / 3 } else { base };
        for i in 0..count {
            n += 1;
            let basket = baskets[(n * 5 + i) % baskets.len()];
            let transfers = if n.is_multiple_of(6) {
                vec![TransferInput {
                    kind: if n.is_multiple_of(12) {
                        "topup_ewallet"
                    } else {
                        "transfer_bank"
                    }
                    .into(),
                    amount: if n.is_multiple_of(12) {
                        100_000
                    } else {
                        250_000
                    },
                    fee: if n.is_multiple_of(12) { 2_500 } else { 5_000 },
                    note: None,
                }]
            } else {
                vec![]
            };
            let method = ["tunai", "tunai", "qris", "tunai", "transfer"][n % 5];
            let name = names[n % names.len()];
            let trx = b
                .transaction_create(CreateInput {
                    customer_name: (!name.is_empty()).then(|| name.to_string()),
                    note: None,
                    payment_method: method.into(),
                    paid: 1_000_000,
                    items: basket
                        .iter()
                        .map(|(s, qty)| InputItem {
                            service_id: id(s),
                            qty: *qty,
                        })
                        .collect(),
                    transfers,
                })
                .unwrap();
            let paid = if method == "tunai" {
                (trx.total + 9_999) / 10_000 * 10_000
            } else {
                trx.total
            };
            let hour = hours[(i * hours.len() / count).min(hours.len() - 1)];
            let local = Local
                .from_local_datetime(&day.and_hms_opt(hour, (n as u32 * 17) % 60, 0).unwrap())
                .earliest()
                .unwrap();
            let stamp = local.with_timezone(&Utc).to_rfc3339();
            let number = format!("TRX-{}-{:04}", day.format("%Y%m%d"), i + 1);
            conn.execute(
                "UPDATE transactions SET number=?2,paid=?3,\"change\"=?3-total,created_at=?4,updated_at=?4 WHERE id=?1",
                rusqlite::params![trx.id, number, paid, stamp],
            )
            .unwrap();
            for table in ["transaction_items", "transfer_entries", "stock_movements"] {
                conn.execute(
                    &format!(
                        "UPDATE {table} SET created_at=?2,updated_at=?2 WHERE transaction_id=?1"
                    ),
                    rusqlite::params![trx.id, stamp],
                )
                .unwrap();
            }
        }
    }
}

fn load_riwayat(s: &mut AppState, d: &Data) {
    let b = s.backend.clone().unwrap();
    let date = DateValue::new(d.today.year(), d.today.month() as _, d.today.day() as _).unwrap();
    s.riwayat.date_from.set_value(Some(date));
    s.riwayat.date_to.set_value(Some(date));
    let ymd = d.today.format("%Y-%m-%d").to_string();
    s.riwayat.transactions = b
        .transactions_list(Filter {
            date_from: Some(ymd.clone()),
            date_to: Some(ymd),
            status: None,
            limit: Some(500),
        })
        .unwrap();
    s.riwayat.loaded_once = true;
}

fn open_detail(s: &mut AppState, with_transfer: bool) {
    let b = s.backend.clone().unwrap();
    let pick = s
        .riwayat
        .transactions
        .iter()
        .find(|t| {
            (t.pass_through > 0) == with_transfer
                && t.status == "selesai"
                && t.customer_name.is_some()
        })
        .or_else(|| {
            s.riwayat
                .transactions
                .iter()
                .find(|t| (t.pass_through > 0) == with_transfer)
        })
        .unwrap()
        .id
        .clone();
    let detail = b.transaction_get(&pick).unwrap();
    s.riwayat.selected_id = Some(pick);
    s.riwayat.selected_detail = Some(detail);
    s.riwayat.detail_open = true;
}

fn load_laporan(s: &mut AppState, d: &Data) {
    let b = s.backend.clone().unwrap();
    let ymd = |back: i64| {
        (d.today - Duration::days(back))
            .format("%Y-%m-%d")
            .to_string()
    };
    let list = |from: String, to: String| {
        b.transactions_list(Filter {
            date_from: Some(from),
            date_to: Some(to),
            status: None,
            limit: Some(5_000),
        })
        .unwrap()
    };
    s.laporan.set_reference_date(d.today);
    s.laporan.services = d.services.clone();
    s.laporan.range_report = Some(b.report_range(&ymd(6), &ymd(0)).unwrap());
    s.laporan.prev_range_report = Some(b.report_range(&ymd(13), &ymd(7)).unwrap());
    s.laporan.range_txs = list(ymd(6), ymd(0));
    s.laporan.prev_range_txs = list(ymd(13), ymd(7));
    s.laporan.range_tx_loaded = true;
    s.laporan.range_loaded_once = true;
}

fn cart(s: &mut AppState, d: &Data) {
    s.kasir
        .add_to_cart(d.service("Fotocopy A4 hitam putih"), 60.0);
    s.kasir.add_to_cart(d.service("Print warna A4"), 4.0);
    s.kasir.add_to_cart(d.service("Jilid lakban + mika"), 1.0);
}

fn transfer_line() -> TransferLine {
    TransferLine {
        kind: "transfer_bank".into(),
        amount: 250_000,
        fee: 5_000,
        note: Some("Rekening atas nama Budi Santoso".into()),
    }
}

fn shots() -> Vec<Shot<'static>> {
    use NavPage::*;
    let tour = (980.0, 694.0);
    // Tabel Stok baru muat utuh di lebar ini.
    let lebar = (1080.0, 765.0);
    let mut v: Vec<Shot<'static>> = vec![
        (
            "hero",
            Kasir,
            (1149.0, 691.0),
            Box::new(|s, d| {
                cart(s, d);
                s.kasir.set_quick_cash(50_000);
            }),
        ),
        (
            "beranda",
            Kasir,
            (1149.0, 691.0),
            Box::new(|s, _| s.screen = fotocopy_app::Screen::Home),
        ),
        (
            "kasir-1",
            Kasir,
            tour,
            Box::new(|s, _| s.kasir.search_edit = TextEdit::new("print")),
        ),
        ("kasir-2", Kasir, tour, Box::new(cart)),
        (
            "kasir-3",
            Kasir,
            tour,
            Box::new(|s, d| {
                cart(s, d);
                s.kasir.set_quick_cash(50_000);
            }),
        ),
        (
            "kasir-4",
            Kasir,
            tour,
            Box::new(|s, d| {
                cart(s, d);
                s.kasir.set_quick_cash(50_000);
                let input = s.kasir.cart.create_input().unwrap();
                let trx = s
                    .backend
                    .clone()
                    .unwrap()
                    .transaction_create(input)
                    .unwrap();
                s.kasir.cart.record_success(trx);
                s.kasir.sync_all_edits_from_cart();
            }),
        ),
        (
            "transfer-1",
            Kasir,
            tour,
            Box::new(|s, _| s.kasir.open_add_transfer_modal()),
        ),
        (
            "transfer-2",
            Kasir,
            tour,
            Box::new(|s, _| {
                s.kasir.add_transfer(transfer_line());
                s.kasir.open_edit_transfer_modal(0);
            }),
        ),
        (
            "transfer-3",
            Kasir,
            tour,
            Box::new(|s, d| {
                s.kasir
                    .add_to_cart(d.service("Fotocopy A4 hitam putih"), 20.0);
                s.kasir.add_transfer(transfer_line());
                s.kasir.set_quick_cash(270_000);
            }),
        ),
        (
            "transfer-4",
            Riwayat,
            tour,
            Box::new(|s, d| {
                load_riwayat(s, d);
                open_detail(s, true);
            }),
        ),
        ("riwayat-1", Riwayat, tour, Box::new(load_riwayat)),
        (
            "riwayat-2",
            Riwayat,
            tour,
            Box::new(|s, d| {
                load_riwayat(s, d);
                open_detail(s, false);
            }),
        ),
        (
            "riwayat-3",
            Riwayat,
            tour,
            Box::new(|s, d| {
                load_riwayat(s, d);
                open_detail(s, false);
                s.riwayat.void_target = s.riwayat.selected_detail.clone();
                s.riwayat.void_reason = TextEdit::new("Salah input jumlah");
            }),
        ),
        (
            "riwayat-4",
            Riwayat,
            tour,
            Box::new(|s, d| {
                load_riwayat(s, d);
                open_detail(s, false);
                let id = s.riwayat.selected_id.take().unwrap();
                let b = s.backend.clone().unwrap();
                b.transaction_void(id, Some("Salah input jumlah".into()))
                    .unwrap();
                s.riwayat.detail_open = false;
                s.riwayat.selected_detail = None;
                load_riwayat(s, d);
            }),
        ),
        (
            "stok-1",
            Stok,
            lebar,
            Box::new(|s, d| s.stok.items = d.stock.clone()),
        ),
        (
            "stok-2",
            Stok,
            lebar,
            Box::new(|s, d| {
                s.stok.items = d.stock.clone();
                s.stok.filter = 1;
            }),
        ),
        (
            "stok-3",
            Stok,
            lebar,
            Box::new(|s, d| {
                s.stok.items = d.stock.clone();
                open_move_with_type(s, &d.stock("Spiral kawat 12mm"), MoveKind::In);
                s.stok.move_qty = TextEdit::new("50");
                s.stok.move_note = TextEdit::new("Beli dari supplier");
            }),
        ),
        (
            "stok-4",
            Stok,
            lebar,
            Box::new(|s, d| {
                s.stok.items = d.stock.clone();
                let item = d.stock("Kertas HVS A4 70gr");
                let b = s.backend.clone().unwrap();
                s.stok.history_movements = b
                    .stock_movements_list(Some(item.id.clone()), Some(200))
                    .unwrap();
                s.stok.history_target = Some(item);
                s.stok.history_modal_open = true;
            }),
        ),
        (
            "laporan-tinggi",
            Laporan,
            (1149.0, 2700.0),
            Box::new(load_laporan),
        ),
        (
            "layanan-daftar",
            Layanan,
            (1000.0, 800.0),
            Box::new(|s, d| {
                s.layanan.services = d.services.clone();
                s.layanan.stock = d.stock.clone();
            }),
        ),
        (
            "pengaturan-tinggi",
            Pengaturan,
            (870.0, 1900.0),
            Box::new(|s, d| {
                s.pengaturan.apply_loaded_settings(&Settings {
                    store_name: s.store_name.clone(),
                    store_address: "Jl. Contoh No. 12".into(),
                    store_phone: "0812-0000-0000".into(),
                });
                s.pengaturan.backups = (0..4)
                    .map(|i| {
                        let day = d.today - Duration::days(i);
                        BackupFile {
                            name: format!("auto-{}-080000-000.db", day.format("%Y%m%d")),
                            size_bytes: 412_000 - i as u64 * 9_300,
                            created_at: format!("{}T01:00:00Z", day.format("%Y-%m-%d")),
                        }
                    })
                    .collect();
            }),
        ),
    ];
    v.push((
        "struk",
        Kasir,
        (1149.0, 900.0),
        Box::new(|s, d| {
            cart(s, d);
            s.kasir.set_quick_cash(50_000);
        }),
    ));
    v
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("berikan folder keluaran"));
    std::fs::create_dir_all(&out).unwrap();
    let only = std::env::args().nth(2);
    let today = Local::now().date_naive();

    let base = tempfile::tempdir().unwrap();
    {
        let b = Backend::open(base.path()).unwrap();
        seed_catalog(&b);
        seed_transactions(&b, &base.path().join("fotocopy.db"), today);
        let a4 = b
            .stock_list()
            .unwrap()
            .into_iter()
            .find(|s| s.name.starts_with("Kertas HVS A4"))
            .unwrap();
        b.stock_move(MoveInput {
            stock_item_id: a4.id,
            r#type: "in".into(),
            qty: 2_500.0,
            note: Some("Beli 5 rim dari supplier".into()),
            ..Default::default()
        })
        .unwrap();
        // Letakkan stok awal sebelum transaksi pertama dan pembelian di sela transaksi hari ini.
        let at = |back: i64, hour: u32| {
            Local
                .from_local_datetime(
                    &(today - Duration::days(back))
                        .and_hms_opt(hour, 5, 0)
                        .unwrap(),
                )
                .earliest()
                .unwrap()
                .with_timezone(&Utc)
                .to_rfc3339()
        };
        let conn = rusqlite::Connection::open(base.path().join("fotocopy.db")).unwrap();
        conn.execute(
            "UPDATE stock_movements SET created_at=?1 WHERE transaction_id IS NULL",
            [at(20, 8)],
        )
        .unwrap();
        conn.execute(
            "UPDATE stock_movements SET created_at=?1 WHERE note LIKE 'Beli 5 rim%'",
            [at(0, 13)],
        )
        .unwrap();
    }

    for (name, page, size, setup) in shots() {
        if only.as_deref().is_some_and(|o| !name.starts_with(o)) {
            continue;
        }
        let dir = tempfile::tempdir().unwrap();
        for f in std::fs::read_dir(base.path()).unwrap().flatten() {
            if f.path().is_file() {
                std::fs::copy(f.path(), dir.path().join(f.file_name())).unwrap();
            }
        }
        let (app, backend) = app_with_temp_backend(dir.path(), page).unwrap();
        let data = Data {
            today,
            services: backend.services_list(false).unwrap(),
            stock: backend.stock_list().unwrap(),
        };
        let mut stepper = HeadlessStepper::new(
            app,
            HeadlessStepperConfig::default()
                .size(size.0, size.1)
                .scale(2.0)
                .dark(false)
                .run_on_ready(false),
        )
        .expect("HeadlessStepper");
        stepper.update(|s, _| {
            s.backend = Some(backend.clone());
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            s.store_name = "Fotocopy Contoh".into();
            s.kasir.services = data.services.clone();
            s.kasir.services_loaded = true;
            setup(s, &data);
        });
        let _ = stepper.step_frames(30).expect("step frames");
        let frame = stepper.read_rgba_buffer().expect("baca frame");
        let png =
            rune::encode_png_rgba8(frame.width, frame.height, &frame.bytes).expect("encode png");
        std::fs::write(out.join(format!("{name}.png")), png).unwrap();
        println!("{name}.png {}x{}", frame.width, frame.height);
    }
}
