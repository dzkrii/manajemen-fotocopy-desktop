use crate::db;
use crate::modal::{SalesCost, modal_terjual};
use crate::stock::{PILIH_BARANG, StockItem, dari_baris};
use chrono::{Duration, NaiveDate};
use serde::Serialize;
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub method: String,
    pub count: i64,
    pub total: i64,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ServiceTotal {
    pub service_id: String,
    pub name: String,
    pub qty: i64,
    pub total: i64,
}
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DailyReport {
    pub date: String,
    pub transaction_count: i64,
    pub revenue: i64,
    /// Modal barang yang terjual; laba kotor = `revenue - cost`.
    pub cost: i64,
    /// Transaksi yang modalnya belum lengkap, sehingga `cost` masih kurang.
    pub cost_incomplete: i64,
    pub transfer_count: i64,
    pub transfer_volume: i64,
    pub transfer_fee_total: i64,
    pub by_payment_method: Vec<Payment>,
    pub by_service: Vec<ServiceTotal>,
    pub low_stock: Vec<StockItem>,
}
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    pub date: String,
    pub count: i64,
    pub total: i64,
    /// Modal barang yang terjual pada hari ini.
    pub cost: i64,
}
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RangeReport {
    pub date_from: String,
    pub date_to: String,
    pub transaction_count: i64,
    pub revenue: i64,
    /// Modal barang yang terjual; laba kotor = `revenue - cost`.
    pub cost: i64,
    /// Transaksi yang modalnya belum lengkap, sehingga `cost` masih kurang.
    pub cost_incomplete: i64,
    pub transfer_count: i64,
    pub transfer_volume: i64,
    pub transfer_fee_total: i64,
    pub by_day: Vec<DayTotal>,
    pub by_payment_method: Vec<Payment>,
    pub by_service: Vec<ServiceTotal>,
}

fn transfer_totals(c: &rusqlite::Connection, start: &str, end: &str, services: &mut Vec<ServiceTotal>) -> Result<(i64, i64, i64), String> {
    let mut q = c.prepare("SELECT e.kind,count(*),sum(e.amount),sum(e.fee) FROM transfer_entries e JOIN transactions t ON t.id=e.transaction_id WHERE e.deleted_at IS NULL AND t.deleted_at IS NULL AND t.status='selesai' AND t.created_at>=?1 AND t.created_at<?2 GROUP BY e.kind").map_err(|e| e.to_string())?;
    let rows = q.query_map(rusqlite::params![start,end], |r| Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,i64>(3)?))).map_err(|e|e.to_string())?;
    let mut totals = (0, 0, 0);
    for row in rows {
        let (kind,count,volume,fee) = row.map_err(|e|e.to_string())?;
        let name = match kind.as_str() { "transfer_bank" => "Admin Transfer Bank", "tarik_tunai" => "Admin Tarik Tunai", "topup_ewallet" => "Admin Top Up E-Wallet", "bayar_tagihan" => "Admin Bayar Tagihan", _ => "Admin Lainnya" };
        services.push(ServiceTotal { service_id: format!("transfer:{kind}"), name: name.into(), qty: count, total: fee });
        totals.0 += count; totals.1 += volume; totals.2 += fee;
    }
    Ok(totals)
}

pub fn report_range_db(
    c: &rusqlite::Connection,
    date_from: &str,
    date_to: &str,
) -> Result<RangeReport, String> {
    let from = NaiveDate::parse_from_str(date_from, "%Y-%m-%d")
        .map_err(|_| "Format tanggal harus YYYY-MM-DD".to_string())?;
    let to = NaiveDate::parse_from_str(date_to, "%Y-%m-%d")
        .map_err(|_| "Format tanggal harus YYYY-MM-DD".to_string())?;
    if from > to {
        return Err("Tanggal awal tidak boleh melebihi tanggal akhir".into());
    }
    let days = (to - from).num_days() + 1;
    if days > 366 {
        return Err("Rentang laporan maksimal 366 hari".into());
    }
    let day_after_to = to
        .succ_opt()
        .ok_or_else(|| "Tanggal akhir tidak valid".to_string())?;
    let mut by_day = Vec::with_capacity(days as usize);
    let mut modal = SalesCost::default();
    for i in 0..days {
        let date = (from + Duration::days(i)).format("%Y-%m-%d").to_string();
        let (start, end) = db::local_day_bounds(&date)?;
        let (count,total)=c.query_row("SELECT count(*),COALESCE(sum(total-pass_through),0) FROM transactions WHERE deleted_at IS NULL AND status='selesai' AND created_at>=?1 AND created_at<?2",rusqlite::params![start,end],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
        let harian = modal_terjual(c, &start, &end)?;
        modal.cost += harian.cost;
        modal.incomplete += harian.incomplete;
        by_day.push(DayTotal {
            date,
            count,
            total,
            cost: harian.cost,
        });
    }
    let (start, _) = db::local_day_bounds(date_from)?;
    let (end, _) = db::local_day_bounds(&day_after_to.format("%Y-%m-%d").to_string())?;
    let (transaction_count,revenue)=c.query_row("SELECT count(*),COALESCE(sum(total-pass_through),0) FROM transactions WHERE deleted_at IS NULL AND status='selesai' AND created_at>=?1 AND created_at<?2",rusqlite::params![start,end],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
    let mut q=c.prepare("SELECT payment_method,count(*),sum(total) FROM transactions WHERE deleted_at IS NULL AND status='selesai' AND created_at>=?1 AND created_at<?2 GROUP BY payment_method").map_err(|e|e.to_string())?;
    let by_payment_method = q
        .query_map(rusqlite::params![start, end], |r| {
            Ok(Payment {
                method: r.get(0)?,
                count: r.get(1)?,
                total: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut q=c.prepare("SELECT ti.service_id,ti.name_snapshot,sum(ti.qty),sum(ti.subtotal) FROM transaction_items ti JOIN transactions t ON t.id=ti.transaction_id WHERE ti.deleted_at IS NULL AND t.deleted_at IS NULL AND t.status='selesai' AND t.created_at>=?1 AND t.created_at<?2 GROUP BY ti.service_id,ti.name_snapshot").map_err(|e|e.to_string())?;
    let mut by_service = q
        .query_map(rusqlite::params![start, end], |r| {
            Ok(ServiceTotal {
                service_id: r.get(0)?,
                name: r.get(1)?,
                qty: r.get(2)?,
                total: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let (transfer_count, transfer_volume, transfer_fee_total) = transfer_totals(c, &start, &end, &mut by_service)?;
    Ok(RangeReport {
        date_from: date_from.into(),
        date_to: date_to.into(),
        transaction_count,
        revenue,
        cost: modal.cost,
        cost_incomplete: modal.incomplete,
        transfer_count,
        transfer_volume,
        transfer_fee_total,
        by_day,
        by_payment_method,
        by_service,
    })
}


pub fn report_daily_db(c: &rusqlite::Connection, date: &str) -> Result<DailyReport, String> {
    let (start, end) = db::local_day_bounds(date)?;
    let (transaction_count,revenue)=c.query_row("SELECT count(*),COALESCE(sum(total-pass_through),0) FROM transactions WHERE deleted_at IS NULL AND status='selesai' AND created_at>=?1 AND created_at<?2",rusqlite::params![start, end],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
    let mut q=c.prepare("SELECT payment_method,count(*),sum(total) FROM transactions WHERE deleted_at IS NULL AND status='selesai' AND created_at>=?1 AND created_at<?2 GROUP BY payment_method").map_err(|e|e.to_string())?;
    let by_payment_method = q
        .query_map(rusqlite::params![start, end], |r| {
            Ok(Payment {
                method: r.get(0)?,
                count: r.get(1)?,
                total: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut q=c.prepare("SELECT ti.service_id,ti.name_snapshot,sum(ti.qty),sum(ti.subtotal) FROM transaction_items ti JOIN transactions t ON t.id=ti.transaction_id WHERE ti.deleted_at IS NULL AND t.deleted_at IS NULL AND t.status='selesai' AND t.created_at>=?1 AND t.created_at<?2 GROUP BY ti.service_id,ti.name_snapshot").map_err(|e|e.to_string())?;
    let mut by_service = q
        .query_map(rusqlite::params![start, end], |r| {
            Ok(ServiceTotal {
                service_id: r.get(0)?,
                name: r.get(1)?,
                qty: r.get(2)?,
                total: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut q = c
        .prepare(&format!("{PILIH_BARANG} AND i.qty<=i.min_qty"))
        .map_err(|e| e.to_string())?;
    let low_stock = q
        .query_map([], dari_baris)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let modal = modal_terjual(c, &start, &end)?;
    let (transfer_count, transfer_volume, transfer_fee_total) =
        transfer_totals(c, &start, &end, &mut by_service)?;
    Ok(DailyReport {
        date: date.to_string(),
        transaction_count,
        revenue,
        cost: modal.cost,
        cost_incomplete: modal.incomplete,
        transfer_count,
        transfer_volume,
        transfer_fee_total,
        by_payment_method,
        by_service,
        low_stock,
    })
}

#[cfg(test)]
mod range_tests {
    use super::*;
    #[test]
    fn range_has_empty_days_and_rejects_bad_ranges() {
        let c = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::initialize(&c).unwrap();
        let report = report_range_db(&c, "2026-01-01", "2026-01-03").unwrap();
        assert_eq!(report.transaction_count, 0);
        assert_eq!(report.revenue, 0);
        assert_eq!(report.by_day.len(), 3);
        assert!(report.by_day.iter().all(|d| d.count == 0 && d.total == 0));
        let (now, _) = crate::db::local_day_bounds("2026-01-01").unwrap();
        c.execute("INSERT INTO transactions(id,number,total,paid,\"change\",payment_method,status,created_at,updated_at) VALUES('void','VOID',900,900,0,'tunai','batal',?1,?1)",[now]).unwrap();
        let without_void = report_range_db(&c, "2026-01-01", "2026-01-03").unwrap();
        assert_eq!(without_void.transaction_count, 0);
        assert_eq!(without_void.revenue, 0);
        assert!(
            report_range_db(&c, "2026-01-02", "2026-01-01")
                .unwrap_err()
                .contains("Tanggal awal")
        );
        assert!(
            report_range_db(&c, "2025-01-01", "2026-01-02")
                .unwrap_err()
                .contains("366")
        );
        assert!(report_range_db(&c, "bad", "2026-01-01").is_err());
    }
}
