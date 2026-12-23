use super::*;
use crate::reports::{report_daily_db, report_range_db};
use crate::services::{PriceTier, ServiceInput, StockUsage, service_save_db};
use crate::stock::{
    MoveInput, StockItem, StockItemInput, stock_list_db, stock_move_db, stock_save_db,
};
use crate::transactions::{CreateInput, InputItem, transaction_create_db, transaction_void_db};

struct Toko {
    c: Connection,
    barang: String,
    layanan: String,
}

impl Toko {
    /// Satu barang dengan stok awal, dan layanan yang memakai `pakai` barang per satuan.
    fn baru(jumlah: f64, total: Option<i64>, pakai: f64) -> Self {
        let c = Connection::open_in_memory().unwrap();
        db::initialize(&c).unwrap();
        let barang = stock_save_db(
            &c,
            StockItemInput {
                name: "Map".into(),
                unit: "pcs".into(),
                qty: jumlah,
                total_cost: total,
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        let mut toko = Self {
            c,
            barang,
            layanan: String::new(),
        };
        toko.layanan = toko.simpan_layanan(None, 7_000, pakai);
        toko
    }
    fn simpan_layanan(&self, id: Option<String>, harga: i64, pakai: f64) -> String {
        service_save_db(
            &self.c,
            ServiceInput {
                id,
                name: "Jual map".into(),
                category: "atk".into(),
                unit: "pcs".into(),
                price: harga,
                active: true,
                tiers: Vec::<PriceTier>::new(),
                stock_usage: vec![StockUsage {
                    id: String::new(),
                    stock_item_id: self.barang.clone(),
                    qty_per_unit: pakai,
                }],
            },
        )
        .unwrap()
        .id
    }
    fn harga(&self, harga: i64) {
        self.simpan_layanan(Some(self.layanan.clone()), harga, 1.0);
    }
    fn gerak(&self, jenis: &str, qty: f64, total_cost: Option<i64>) -> StockItem {
        stock_move_db(
            MoveInput {
                stock_item_id: self.barang.clone(),
                r#type: jenis.into(),
                qty,
                note: None,
                total_cost,
            },
            &self.c,
        )
        .unwrap()
    }
    fn jual(&mut self, qty: i64) -> String {
        transaction_create_db(
            &mut self.c,
            CreateInput {
                customer_name: None,
                note: None,
                payment_method: "tunai".into(),
                paid: 100_000_000,
                items: vec![InputItem {
                    service_id: self.layanan.clone(),
                    qty,
                }],
                transfers: vec![],
            },
        )
        .unwrap()
        .id
    }
    /// (omzet, modal, transaksi tanpa modal lengkap) hari ini; harian dan rentang harus sama.
    fn laporan(&self) -> (i64, i64, i64) {
        let hari = db::local_date();
        let h = report_daily_db(&self.c, &hari).unwrap();
        let r = report_range_db(&self.c, &hari, &hari).unwrap();
        assert_eq!(
            (h.revenue, h.cost, h.cost_incomplete),
            (r.revenue, r.cost, r.cost_incomplete)
        );
        assert_eq!(r.by_day[0].cost, r.cost);
        (r.revenue, r.cost, r.cost_incomplete)
    }
    fn barang(&self) -> StockItem {
        stock_list_db(&self.c).unwrap().remove(0)
    }
    fn sisa(&self) -> Vec<(f64, Option<f64>)> {
        stock_batches_db(&self.c, &self.barang)
            .unwrap()
            .into_iter()
            .map(|b| (b.qty_left, b.unit_cost))
            .collect()
    }
}

#[test]
fn barang_lama_tetap_memakai_modal_lama_setelah_harga_naik() {
    // 10 barang modal 5.000 dijual 7.000, lalu beli lagi 10 dengan modal 6.000 dan dijual 8.000.
    let mut t = Toko::baru(10.0, Some(50_000), 1.0);
    t.jual(1);
    assert_eq!(t.laporan(), (7_000, 5_000, 0));

    t.gerak("in", 10.0, Some(60_000));
    t.harga(8_000);
    assert_eq!(t.sisa(), [(9.0, Some(5_000.0)), (10.0, Some(6_000.0))]);
    // Omzet dan modal yang sudah terjadi tidak ikut berubah.
    assert_eq!(t.laporan(), (7_000, 5_000, 0));

    // Barang lama dijual 8.000 dengan modal tetap 5.000: laba 3.000.
    t.jual(1);
    assert_eq!(t.laporan(), (15_000, 10_000, 0));

    // Penjualan yang melewati dua pembelian: 8 barang lama dan 2 barang baru.
    t.jual(10);
    assert_eq!(t.laporan(), (95_000, 10_000 + 8 * 5_000 + 2 * 6_000, 0));
    assert_eq!(t.sisa(), [(8.0, Some(6_000.0))]);
    assert_eq!(t.barang().unit_cost, Some(6_000.0));

    // Setelah semua terjual, total modal sama persis dengan total belanja.
    t.jual(8);
    assert_eq!(t.laporan(), (159_000, 110_000, 0));
}

#[test]
fn transaksi_batal_mengembalikan_barang_ke_modal_asalnya() {
    let mut t = Toko::baru(3.0, Some(15_000), 1.0);
    t.gerak("in", 5.0, Some(30_000));
    let trx = t.jual(4);
    assert_eq!(t.sisa(), [(4.0, Some(6_000.0))]);
    transaction_void_db(&mut t.c, trx, None).unwrap();
    assert_eq!(t.sisa(), [(3.0, Some(5_000.0)), (5.0, Some(6_000.0))]);
    assert_eq!(t.laporan(), (0, 0, 0));
    assert_eq!(t.barang().qty, 8.0);
}

#[test]
fn modal_yang_diisi_belakangan_melengkapi_laba() {
    let mut t = Toko::baru(10.0, None, 1.0);
    assert!(t.barang().cost_missing);
    t.jual(10);
    assert_eq!(t.laporan(), (70_000, 0, 1));
    // Kelompok yang habis tetap bisa diisi selama modalnya kosong.
    let kelompok = stock_batches_db(&t.c, &t.barang).unwrap();
    assert_eq!(kelompok.len(), 1);
    let simpan = |modal: f64| {
        stock_save_db(
            &t.c,
            StockItemInput {
                id: Some(t.barang.clone()),
                name: "Map".into(),
                unit: "pcs".into(),
                batch_costs: vec![BatchCostInput {
                    id: kelompok[0].id.clone(),
                    unit_cost: modal,
                }],
                ..Default::default()
            },
        )
    };
    assert!(simpan(-1.0).is_err());
    assert!(simpan(f64::NAN).is_err());
    simpan(5_000.0).unwrap();
    assert_eq!(t.laporan(), (70_000, 50_000, 0));
    assert!(!t.barang().cost_missing);
}

#[test]
fn koreksi_dan_barang_keluar_menjaga_jumlah_kelompok() {
    let t = Toko::baru(10.0, Some(50_000), 1.0);
    t.gerak("in", 10.0, Some(60_000));
    t.gerak("out", 4.0, None);
    assert_eq!(t.sisa(), [(6.0, Some(5_000.0)), (10.0, Some(6_000.0))]);
    t.gerak("adjust", 9.0, None);
    assert_eq!(t.sisa(), [(9.0, Some(6_000.0))]);
    // Kelebihan hitung fisik memakai modal terakhir.
    t.gerak("adjust", 11.0, None);
    assert_eq!(t.sisa(), [(9.0, Some(6_000.0)), (2.0, Some(6_000.0))]);
    // Barang rusak bukan penjualan, jadi tidak masuk modal terjual.
    assert_eq!(t.laporan(), (0, 0, 0));
}

#[test]
fn pemakaian_pecahan_tidak_menyisakan_atau_kehilangan_modal() {
    let mut t = Toko::baru(1.0, Some(10_000), 0.1);
    for _ in 0..10 {
        t.jual(1);
    }
    assert_eq!(t.laporan(), (70_000, 10_000, 0));
    assert!(t.sisa().is_empty());
}

#[test]
fn harga_beli_negatif_ditolak_tanpa_mengubah_stok() {
    let t = Toko::baru(1.0, Some(0), 1.0);
    let masuk = MoveInput {
        stock_item_id: t.barang.clone(),
        r#type: "in".into(),
        qty: 5.0,
        note: None,
        total_cost: Some(-1),
    };
    assert!(stock_move_db(masuk, &t.c).is_err());
    assert_eq!(t.barang().qty, 1.0);
    // Barang gratis (modal 0) sah dan tidak dianggap belum diisi.
    assert!(!t.barang().cost_missing);
}

#[test]
fn data_versi_lama_tetap_utuh_dan_ditandai_belum_ada_modal() {
    let mut c = Connection::open_in_memory().unwrap();
    c.execute_batch(concat!(
        include_str!("../../migrations/0001_initial.sql"),
        include_str!("../../migrations/0002_settings.sql"),
        include_str!("../../migrations/0003_transfer.sql"),
        "INSERT INTO schema_migrations VALUES ('0001','x'),('0002','x'),('0003','x');"
    ))
    .unwrap();
    let kini = db::now();
    c.execute("INSERT INTO stock_items(id,name,unit,qty,min_qty,created_at,updated_at) VALUES('s','Kertas','lembar',90,10,?1,?1)", [&kini]).unwrap();
    c.execute("INSERT INTO transactions(id,number,total,paid,\"change\",payment_method,status,created_at,updated_at) VALUES('t','TRX-1',5000,5000,0,'tunai','selesai',?1,?1)", [&kini]).unwrap();
    c.execute("INSERT INTO stock_movements(id,stock_item_id,type,qty,transaction_id,created_at,updated_at) VALUES('m','s','out',10,'t',?1,?1)", [&kini]).unwrap();
    db::initialize(&c).unwrap();

    let barang = stock_list_db(&c).unwrap().remove(0);
    assert_eq!(
        (barang.qty, barang.unit_cost, barang.cost_missing),
        (90.0, None, true)
    );
    let hari = db::local_date();
    let r = report_daily_db(&c, &hari).unwrap();
    assert_eq!((r.revenue, r.cost, r.cost_incomplete), (5_000, 0, 1));

    // Membatalkan transaksi lama mengembalikan stok sebagai barang tanpa modal.
    transaction_void_db(&mut c, "t".into(), None).unwrap();
    assert_eq!(stock_list_db(&c).unwrap()[0].qty, 100.0);
    let sisa: f64 = stock_batches_db(&c, "s")
        .unwrap()
        .iter()
        .map(|b| b.qty_left)
        .sum();
    assert_eq!(sisa, 100.0);
}
