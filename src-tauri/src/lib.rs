mod backup;
mod db;
mod google;
mod reports;
mod services;
mod settings;
mod stock;
mod transactions;

use std::sync::Mutex;
use tauri::Manager;

pub struct AppDb(pub Mutex<rusqlite::Connection>);

#[cfg(test)]
mod tests {
    use crate::{db, reports, services, stock, transactions};
    use rusqlite::{Connection, params};

    fn fixture() -> (Connection, String, String) {
        let c = Connection::open_in_memory().unwrap();
        db::initialize(&c).unwrap();
        let stamp = db::now();
        let service = db::id();
        let stock = db::id();
        c.execute("INSERT INTO services(id,name,category,unit,price,active,created_at,updated_at) VALUES(?1,'Fotocopy','fotocopy','lembar',100,1,?2,?2)", params![service, stamp]).unwrap();
        c.execute("INSERT INTO service_price_tiers(id,service_id,min_qty,price,created_at,updated_at) VALUES(?1,?2,3,80,?3,?3)", params![db::id(), service, stamp]).unwrap();
        c.execute("INSERT INTO service_price_tiers(id,service_id,min_qty,price,created_at,updated_at) VALUES(?1,?2,5,60,?3,?3)", params![db::id(), service, stamp]).unwrap();
        c.execute("INSERT INTO stock_items(id,name,unit,qty,min_qty,created_at,updated_at) VALUES(?1,'Kertas','lembar',10,8,?2,?2)", params![stock, stamp]).unwrap();
        c.execute("INSERT INTO service_stock_usage(id,service_id,stock_item_id,qty_per_unit,created_at,updated_at) VALUES(?1,?2,?3,0.25,?4,?4)", params![db::id(), service, stock, stamp]).unwrap();
        (c, service, stock)
    }
    fn create(
        c: &mut Connection,
        service: &str,
        qty: i64,
        paid: i64,
        method: &str,
    ) -> Result<transactions::Transaction, String> {
        transactions::transaction_create_db(
            c,
            transactions::CreateInput {
                customer_name: None,
                note: None,
                payment_method: method.into(),
                paid,
                items: vec![transactions::InputItem {
                    service_id: service.into(),
                    qty,
                }],
            },
        )
    }
    #[test]
    fn tier_price_uses_highest_eligible_threshold_and_default_below() {
        let (mut c, service, _) = fixture();
        let first = create(&mut c, &service, 2, 200, "tunai").unwrap();
        assert_eq!(first.total, 200);
        assert_eq!(
            first.number,
            format!("TRX-{}-0001", db::local_date().replace('-', ""))
        );
        assert_eq!(
            create(&mut c, &service, 4, 320, "tunai").unwrap().total,
            320
        );
        assert!(
            create(&mut c, &service, 2, 200, "tunai")
                .unwrap()
                .number
                .ends_with("0003")
        );
        assert_eq!(
            create(&mut c, &service, 6, 360, "tunai").unwrap().total,
            360
        );
    }
    #[test]
    fn transaction_create_total_payment_stock_and_rollback() {
        let (mut c, service, stock) = fixture();
        let err = create(&mut c, &service, 4, 319, "tunai").unwrap_err();
        assert_eq!(err, "Uang dibayar kurang dari total");
        assert_eq!(
            c.query_row("SELECT count(*) FROM transactions", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            c.query_row("SELECT qty FROM stock_items WHERE id=?1", [&stock], |r| r
                .get::<_, f64>(
                0
            ))
            .unwrap(),
            10.0
        );
        let t = create(&mut c, &service, 4, 400, "tunai").unwrap();
        assert_eq!(t.total, 320);
        assert_eq!(
            c.query_row("SELECT qty FROM stock_items WHERE id=?1", [&stock], |r| r
                .get::<_, f64>(
                0
            ))
            .unwrap(),
            9.0
        );
        c.execute("UPDATE stock_items SET qty=0 WHERE id=?1", [&stock])
            .unwrap();
        assert!(
            create(&mut c, &service, 4, 320, "tunai")
                .unwrap_err()
                .contains("Stok tidak cukup")
        );
        assert_eq!(
            c.query_row("SELECT count(*) FROM transactions", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM stock_movements WHERE type='out'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
    }
    #[test]
    fn void_restores_stock_and_cannot_repeat() {
        let (mut c, service, stock) = fixture();
        let t = create(&mut c, &service, 4, 320, "transfer").unwrap();
        let canceled =
            transactions::transaction_void_db(&mut c, t.id.clone(), Some("salah".into())).unwrap();
        assert_eq!(canceled.status, "batal");
        assert_eq!(
            c.query_row("SELECT qty FROM stock_items WHERE id=?1", [&stock], |r| r
                .get::<_, f64>(
                0
            ))
            .unwrap(),
            10.0
        );
        assert_eq!(c.query_row("SELECT type FROM stock_movements WHERE transaction_id=?1 ORDER BY rowid DESC LIMIT 1", [&t.id], |r| r.get::<_,String>(0)).unwrap(), "in");
        assert!(
            transactions::transaction_void_db(&mut c, t.id, None)
                .unwrap_err()
                .contains("sudah dibatalkan")
        );
    }
    #[test]
    fn daily_report_uses_local_day_excludes_void_and_aggregates() {
        let (mut c, service, _) = fixture();
        create(&mut c, &service, 4, 320, "transfer").unwrap();
        let canceled = create(&mut c, &service, 2, 200, "tunai").unwrap();
        transactions::transaction_void_db(&mut c, canceled.id, None).unwrap();
        c.execute("UPDATE stock_items SET min_qty=9", []).unwrap();
        let report = reports::report_daily_db(&c, &db::local_date()).unwrap();
        assert_eq!(report.transaction_count, 1);
        assert_eq!(report.revenue, 320);
        assert_eq!(report.by_payment_method[0].method, "transfer");
        assert_eq!(report.by_payment_method[0].total, 320);
        assert_eq!(report.by_service[0].qty, 4);
        assert_eq!(report.by_service[0].total, 320);
        assert_eq!(report.low_stock.len(), 1);
    }
    #[test]
    fn soft_deleted_rows_are_excluded_and_local_day_handles_utc_midnight_edge() {
        let (mut c, service, stock) = fixture();
        let stamp = db::now();
        c.execute(
            "UPDATE services SET deleted_at=?1 WHERE id=?2",
            params![stamp, service],
        )
        .unwrap();
        c.execute(
            "UPDATE stock_items SET deleted_at=?1 WHERE id=?2",
            params![stamp, stock],
        )
        .unwrap();
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM services WHERE deleted_at IS NULL",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM stock_items WHERE deleted_at IS NULL",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
        let near_midnight = chrono::DateTime::parse_from_rfc3339("2026-01-01T18:30:00Z")
            .unwrap()
            .to_utc();
        let offset7 = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
        assert_eq!(db::local_date_at(near_midnight, offset7), "2026-01-02");
        let (start, end) = db::local_day_bounds_at("2026-01-02", offset7).unwrap();
        assert!("2026-01-01T18:30:00+00:00" >= start.as_str());
        assert!("2026-01-01T18:30:00+00:00" < end.as_str());
        c.execute(
            "UPDATE services SET deleted_at=NULL WHERE id=?1",
            [&service],
        )
        .unwrap();
        c.execute(
            "UPDATE stock_items SET deleted_at=NULL WHERE id=?1",
            [&stock],
        )
        .unwrap();
        let transaction = create(&mut c, &service, 2, 200, "tunai").unwrap();
        c.execute(
            "UPDATE transactions SET created_at='2026-01-01T18:30:00+00:00' WHERE id=?1",
            [&transaction.id],
        )
        .unwrap();
        let local_jan_2 = transactions::transactions_list_db(
            &c,
            transactions::Filter {
                date_from: Some("2026-01-02".into()),
                date_to: Some("2026-01-02".into()),
                status: None,
                limit: None,
            },
        )
        .unwrap();
        assert_eq!(local_jan_2.len(), 1);
        assert!(
            transactions::transactions_list_db(
                &c,
                transactions::Filter {
                    date_from: Some("2026-01-01".into()),
                    date_to: Some("2026-01-01".into()),
                    status: None,
                    limit: None
                }
            )
            .unwrap()
            .is_empty()
        );
        assert_eq!(
            reports::report_daily_db(&c, "2026-01-02")
                .unwrap()
                .transaction_count,
            1
        );
        let different_edge = chrono::DateTime::parse_from_rfc3339("2026-01-01T16:30:00Z")
            .unwrap()
            .to_utc();
        let offset8 = chrono::FixedOffset::east_opt(8 * 3600).unwrap();
        assert_eq!(db::local_date_at(different_edge, offset7), "2026-01-01");
        assert_eq!(db::local_date_at(different_edge, offset8), "2026-01-02");
        let (start_utc8, _) = db::local_day_bounds_at("2026-01-02", offset8).unwrap();
        assert_eq!(start_utc8, "2026-01-01T16:00:00+00:00");
    }
    #[test]
    fn stock_adjust_is_absolute_and_out_cannot_make_negative_stock() {
        let (c, _, stock_id) = fixture();
        let error = stock::movement(&c, &stock_id, "out", 11.0, None, None).unwrap_err();
        assert!(error.contains("Stok tidak cukup"));
        assert_eq!(stock::get(&c, &stock_id).unwrap().qty, 10.0);
        stock::movement(&c, &stock_id, "adjust", 6.0, None, None).unwrap();
        assert_eq!(stock::get(&c, &stock_id).unwrap().qty, 6.0);
        assert_eq!(
            c.query_row(
                "SELECT qty FROM stock_movements WHERE type='adjust' ORDER BY rowid DESC LIMIT 1",
                [],
                |r| r.get::<_, f64>(0)
            )
            .unwrap(),
            -4.0
        );
        stock::movement(&c, &stock_id, "adjust", 9.0, None, None).unwrap();
        assert_eq!(
            c.query_row(
                "SELECT qty FROM stock_movements WHERE type='adjust' ORDER BY rowid DESC LIMIT 1",
                [],
                |r| r.get::<_, f64>(0)
            )
            .unwrap(),
            3.0
        );
    }
    #[test]
    fn stock_save_records_initial_stock_and_does_not_overwrite_existing_qty() {
        let c = Connection::open_in_memory().unwrap();
        db::initialize(&c).unwrap();
        let item = stock::stock_save_db(
            &c,
            stock::StockItemInput {
                id: None,
                name: "Tinta".into(),
                unit: "pcs".into(),
                qty: 5.0,
                min_qty: 1.0,
            },
        )
        .unwrap();
        assert_eq!(item.qty, 5.0);
        assert_eq!(
            c.query_row(
                "SELECT type FROM stock_movements WHERE stock_item_id=?1",
                [&item.id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "in"
        );
        let updated = stock::stock_save_db(
            &c,
            stock::StockItemInput {
                id: Some(item.id.clone()),
                name: "Tinta baru".into(),
                unit: "pcs".into(),
                qty: 999.0,
                min_qty: 2.0,
            },
        )
        .unwrap();
        assert_eq!(updated.qty, 5.0);
    }
    #[test]
    fn service_save_replaces_tiers_and_usage_with_fresh_ids() {
        let (c, service_id, stock_id) = fixture();
        let replacement = services::service_save_db(
            &c,
            services::ServiceInput {
                id: Some(service_id.clone()),
                name: "Fotocopy baru".into(),
                category: "fotocopy".into(),
                unit: "lembar".into(),
                price: 110,
                active: true,
                tiers: vec![services::PriceTier {
                    id: String::new(),
                    min_qty: 10,
                    price: 70,
                }],
                stock_usage: vec![services::StockUsage {
                    id: String::new(),
                    stock_item_id: stock_id,
                    qty_per_unit: 0.5,
                }],
            },
        )
        .unwrap();
        assert_eq!(replacement.tiers.len(), 1);
        assert_eq!(replacement.tiers[0].min_qty, 10);
        assert!(!replacement.tiers[0].id.is_empty());
        assert_eq!(replacement.stock_usage.len(), 1);
        assert!(!replacement.stock_usage[0].id.is_empty());
        assert_eq!(c.query_row("SELECT count(*) FROM service_price_tiers WHERE service_id=?1 AND deleted_at IS NULL", [&service_id], |r| r.get::<_,i64>(0)).unwrap(), 1);
        assert_eq!(c.query_row("SELECT count(*) FROM service_price_tiers WHERE service_id=?1 AND deleted_at IS NOT NULL", [&service_id], |r| r.get::<_,i64>(0)).unwrap(), 2);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = rusqlite::Connection::open(dir.join("fotocopy.db"))?;
            db::initialize(&conn).map_err(std::io::Error::other)?;
            #[cfg(debug_assertions)]
            db::seed(&conn).map_err(std::io::Error::other)?;
            app.manage(AppDb(Mutex::new(conn)));
            let handle = app.handle().clone();
            google::start_auto_backup_scheduler(handle.clone());
            std::thread::spawn(move || {
                backup::startup_auto_backup(handle);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            services::services_list,
            services::service_save,
            services::service_delete,
            stock::stock_list,
            stock::stock_save,
            stock::stock_delete,
            stock::stock_move,
            stock::stock_movements_list,
            transactions::transaction_create,
            transactions::transactions_list,
            transactions::transaction_get,
            transactions::transaction_void,
            reports::report_daily,
            reports::report_range,
            settings::settings_get,
            settings::settings_save,
            backup::backup_export_dialog,
            backup::backup_import_dialog,
            backup::backup_auto_list,
            backup::backup_now,
            backup::backup_restore,
            google::google_status,
            google::google_sign_in,
            google::google_sign_out,
            google::google_set_auto_backup,
            google::cloud_backup_now,
            google::cloud_backup_list,
            google::cloud_backup_restore,
            google::cloud_backup_delete
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan aplikasi");
}
