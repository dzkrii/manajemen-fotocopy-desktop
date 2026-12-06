use crate::{AppDb, db};
use serde::{Deserialize, Serialize};
use tauri::State;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputItem {
    pub service_id: String,
    pub qty: i64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInput {
    pub customer_name: Option<String>,
    pub note: Option<String>,
    pub payment_method: String,
    pub paid: i64,
    pub items: Vec<InputItem>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub transaction_id: String,
    pub service_id: String,
    pub name_snapshot: String,
    pub unit_snapshot: String,
    pub qty: i64,
    pub unit_price: i64,
    pub subtotal: i64,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: String,
    pub number: String,
    pub total: i64,
    pub paid: i64,
    pub change: i64,
    pub payment_method: String,
    pub customer_name: Option<String>,
    pub note: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<Item>>,
}
fn get(c: &rusqlite::Connection, id: &str, with_items: bool) -> Result<Transaction, String> {
    let mut t=c.query_row("SELECT id,number,total,paid,\"change\",payment_method,customer_name,note,status,created_at,updated_at FROM transactions WHERE id=?1 AND deleted_at IS NULL",[id],|r|Ok(Transaction{id:r.get(0)?,number:r.get(1)?,total:r.get(2)?,paid:r.get(3)?,change:r.get(4)?,payment_method:r.get(5)?,customer_name:r.get(6)?,note:r.get(7)?,status:r.get(8)?,created_at:r.get(9)?,updated_at:r.get(10)?,items:None})).map_err(|e|e.to_string())?;
    if with_items {
        let mut q=c.prepare("SELECT id,transaction_id,service_id,name_snapshot,unit_snapshot,qty,unit_price,subtotal FROM transaction_items WHERE transaction_id=?1 AND deleted_at IS NULL").map_err(|e|e.to_string())?;
        t.items = Some(
            q.query_map([id], |r| {
                Ok(Item {
                    id: r.get(0)?,
                    transaction_id: r.get(1)?,
                    service_id: r.get(2)?,
                    name_snapshot: r.get(3)?,
                    unit_snapshot: r.get(4)?,
                    qty: r.get(5)?,
                    unit_price: r.get(6)?,
                    subtotal: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?,
        );
    }
    Ok(t)
}
#[tauri::command]
pub fn transaction_create(
    input: CreateInput,
    state: State<'_, AppDb>,
) -> Result<Transaction, String> {
    let mut c = db::conn(&state)?;
    transaction_create_db(&mut c, input)
}
pub fn transaction_create_db(
    c: &mut rusqlite::Connection,
    input: CreateInput,
) -> Result<Transaction, String> {
    if !["tunai", "transfer", "qris"].contains(&input.payment_method.as_str())
        || input.items.is_empty()
    {
        return Err("Data transaksi tidak valid".into());
    }
    let tx = c.transaction().map_err(|e| e.to_string())?;
    let id = db::id();
    let stamp = db::now();
    let day = chrono::DateTime::parse_from_rfc3339(&stamp)
        .map(|value| db::local_date_for(value.to_utc()))
        .unwrap_or_else(|_| db::local_date())
        .replace('-', "");
    let seq: i64 = tx
        .query_row(
            "SELECT count(*)+1 FROM transactions WHERE substr(number,5,8)=?1",
            [&day],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let number = format!("TRX-{day}-{seq:04}");
    let mut total = 0;
    let mut lines = Vec::new();
    for line in &input.items {
        if line.qty <= 0 {
            return Err("Jumlah layanan harus lebih dari nol".into());
        }
        let (name,unit,base):(String,String,i64)=tx.query_row("SELECT name,unit,price FROM services WHERE id=?1 AND active=1 AND deleted_at IS NULL",[&line.service_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"Layanan tidak tersedia".to_string())?;
        let tier:Option<i64>=tx.query_row("SELECT price FROM service_price_tiers WHERE service_id=?1 AND min_qty<=?2 AND deleted_at IS NULL ORDER BY min_qty DESC LIMIT 1",rusqlite::params![line.service_id,line.qty],|r|r.get(0)).ok();
        let price = tier.unwrap_or(base);
        let sub = price
            .checked_mul(line.qty)
            .ok_or("Total transaksi terlalu besar")?;
        total += sub;
        lines.push((line.service_id.clone(), name, unit, line.qty, price, sub));
    }
    if input.paid < total {
        return Err("Uang dibayar kurang dari total".into());
    }
    tx.execute("INSERT INTO transactions(id,number,total,paid,\"change\",payment_method,customer_name,note,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'selesai',?9,?9)",rusqlite::params![id,number,total,input.paid,input.paid-total,input.payment_method,input.customer_name,input.note,stamp]).map_err(|e|e.to_string())?;
    for (sid, name, unit, qty, price, sub) in lines {
        tx.execute("INSERT INTO transaction_items(id,transaction_id,service_id,name_snapshot,unit_snapshot,qty,unit_price,subtotal,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?9)",rusqlite::params![db::id(),id,sid,name,unit,qty,price,sub,stamp]).map_err(|e|e.to_string())?;
        let mut q=tx.prepare("SELECT stock_item_id,qty_per_unit FROM service_stock_usage WHERE service_id=?1 AND deleted_at IS NULL").map_err(|e|e.to_string())?;
        let usages = q
            .query_map([&sid], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(q);
        for (item, per) in usages {
            crate::stock::movement(
                &tx,
                &item,
                "out",
                per * qty as f64,
                Some("Pemakaian transaksi"),
                Some(&id),
            )?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    get(c, &id, true)
}
#[tauri::command]
pub fn transaction_get(id: String, state: State<'_, AppDb>) -> Result<Transaction, String> {
    let c = db::conn(&state)?;
    get(&c, &id, true)
}
#[tauri::command]
pub fn transactions_list(
    filter: Filter,
    state: State<'_, AppDb>,
) -> Result<Vec<Transaction>, String> {
    let c = db::conn(&state)?;
    transactions_list_db(&c, filter)
}
pub fn transactions_list_db(
    c: &rusqlite::Connection,
    filter: Filter,
) -> Result<Vec<Transaction>, String> {
    let from = filter
        .date_from
        .as_deref()
        .map(db::local_day_bounds)
        .transpose()?;
    let to = filter
        .date_to
        .as_deref()
        .map(db::local_day_bounds)
        .transpose()?;
    let mut q=c.prepare("SELECT id FROM transactions WHERE deleted_at IS NULL AND (?1 IS NULL OR created_at>=?1) AND (?2 IS NULL OR created_at<?2) AND (?3 IS NULL OR status=?3) ORDER BY created_at DESC LIMIT ?4").map_err(|e|e.to_string())?;
    let ids = q
        .query_map(
            rusqlite::params![
                from.as_ref().map(|v| v.0.as_str()),
                to.as_ref().map(|v| v.1.as_str()),
                filter.status,
                filter.limit.unwrap_or(100)
            ],
            |r| r.get::<_, String>(0),
        )
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    ids.iter().map(|id| get(c, id, false)).collect()
}
#[tauri::command]
pub fn transaction_void(
    id: String,
    reason: Option<String>,
    state: State<'_, AppDb>,
) -> Result<Transaction, String> {
    let mut c = db::conn(&state)?;
    transaction_void_db(&mut c, id, reason)
}
pub fn transaction_void_db(
    c: &mut rusqlite::Connection,
    id: String,
    reason: Option<String>,
) -> Result<Transaction, String> {
    let tx = c.transaction().map_err(|e| e.to_string())?;
    let status: String = tx
        .query_row(
            "SELECT status FROM transactions WHERE id=?1 AND deleted_at IS NULL",
            [&id],
            |r| r.get(0),
        )
        .map_err(|_| "Transaksi tidak ditemukan".to_string())?;
    if status == "batal" {
        return Err("Transaksi sudah dibatalkan".into());
    }
    let mut q=tx.prepare("SELECT stock_item_id,qty FROM stock_movements WHERE transaction_id=?1 AND type='out' AND deleted_at IS NULL").map_err(|e|e.to_string())?;
    let rows = q
        .query_map([&id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    drop(q);
    for (item, qty) in rows {
        crate::stock::movement(
            &tx,
            &item,
            "in",
            qty,
            Some("Pengembalian transaksi batal"),
            Some(&id),
        )?
    }
    let note = reason.map(|r| {
        format!(
            "{} | Alasan batal: {}",
            tx.query_row(
                "SELECT COALESCE(note,'') FROM transactions WHERE id=?1",
                [&id],
                |r| r.get::<_, String>(0)
            )
            .unwrap_or_default(),
            r
        )
    });
    let stamp = db::now();
    tx.execute(
        "UPDATE transactions SET status='batal',note=COALESCE(?1,note),updated_at=?2 WHERE id=?3",
        rusqlite::params![note, stamp, id],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    get(c, &id, true)
}
