use fotocopy_app::backend::Backend;
use fotocopy_core::{
    db,
    services::{ServiceInput, StockUsage},
    stock::StockItemInput,
    transactions::{CreateInput, InputItem},
};

#[test]
fn transaksi_laporan_dan_cadangan() {
    let dir = tempfile::tempdir().unwrap();
    let backend = Backend::open(dir.path()).unwrap();
    assert!(dir.path().join("fotocopy.db").exists());
    let stock = backend
        .stock_save(StockItemInput {
            id: None,
            name: "Kertas".into(),
            unit: "lembar".into(),
            qty: 100.0,
            min_qty: 5.0,
            ..Default::default()
        })
        .unwrap();
    let service = backend
        .service_save(ServiceInput {
            id: None,
            name: "Fotokopi".into(),
            category: "Fotokopi".into(),
            unit: "lembar".into(),
            price: 500,
            active: true,
            tiers: vec![],
            stock_usage: vec![StockUsage {
                id: String::new(),
                stock_item_id: stock.id,
                qty_per_unit: 1.0,
            }],
        })
        .unwrap();
    backend
        .transaction_create(CreateInput {
            transfers: vec![],
            customer_name: None,
            note: None,
            payment_method: "tunai".into(),
            paid: 1000,
            items: vec![InputItem {
                service_id: service.id,
                qty: 2,
            }],
        })
        .unwrap();
    assert_eq!(
        backend.report_daily(&db::local_date()).unwrap().revenue,
        1000
    );
    let backup = dir.path().join("ekspor.db");
    backend.backup_export(&backup).unwrap();
    backend.backup_import(&backup).unwrap();
    assert_eq!(
        backend.report_daily(&db::local_date()).unwrap().revenue,
        1000
    );
}
