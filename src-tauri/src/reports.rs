use crate::stock::StockItem;
use crate::{AppDb, db};
use serde::Serialize;
use tauri::State;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub method: String,
    pub count: i64,
    pub total: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceTotal {
    pub service_id: String,
    pub name: String,
    pub qty: i64,
    pub total: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyReport {
    pub date: String,
    pub transaction_count: i64,
    pub revenue: i64,
    pub by_payment_method: Vec<Payment>,
    pub by_service: Vec<ServiceTotal>,
    pub low_stock: Vec<StockItem>,
}
#[tauri::command]
pub fn report_daily(date: String, state: State<'_, AppDb>) -> Result<DailyReport, String> {
    let c = db::conn(&state)?;
    report_daily_db(&c, &date)
}
pub fn report_daily_db(c: &rusqlite::Connection, date: &str) -> Result<DailyReport, String> {
    let (start, end) = db::local_day_bounds(date)?;
    let (transaction_count,revenue)=c.query_row("SELECT count(*),COALESCE(sum(total),0) FROM transactions WHERE deleted_at IS NULL AND status='selesai' AND created_at>=?1 AND created_at<?2",rusqlite::params![start, end],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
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
    let by_service = q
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
    let mut q=c.prepare("SELECT id,name,unit,qty,min_qty,created_at,updated_at FROM stock_items WHERE deleted_at IS NULL AND qty<=min_qty").map_err(|e|e.to_string())?;
    let low_stock = q
        .query_map([], |r| {
            let qty: f64 = r.get(3)?;
            let min_qty: f64 = r.get(4)?;
            Ok(StockItem {
                id: r.get(0)?,
                name: r.get(1)?,
                unit: r.get(2)?,
                qty,
                min_qty,
                is_low: qty <= min_qty,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(DailyReport {
        date: date.to_string(),
        transaction_count,
        revenue,
        by_payment_method,
        by_service,
        low_stock,
    })
}
