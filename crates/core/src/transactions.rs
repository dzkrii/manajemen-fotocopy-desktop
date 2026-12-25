use crate::db;
use serde::{Deserialize, Serialize};
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputItem {
    pub service_id: String,
    pub qty: i64,
}
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TransferInput { pub kind: String, pub amount: i64, pub fee: i64, pub note: Option<String> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInput {
    pub customer_name: Option<String>,
    pub note: Option<String>,
    pub payment_method: String,
    pub paid: i64,
    pub items: Vec<InputItem>,
    #[serde(default)]
    pub transfers: Vec<TransferInput>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub status: Option<String>,
    /// Jumlah transaksi terbaru yang dimuat; `None` memuat semuanya.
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
pub struct TransferEntry { pub id: String, pub transaction_id: String, pub kind: String, pub amount: i64, pub fee: i64, pub note: Option<String> }
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: String,
    pub number: String,
    pub total: i64,
    pub pass_through: i64,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transfers: Option<Vec<TransferEntry>>,
}
pub fn get(c: &rusqlite::Connection, id: &str, with_items: bool) -> Result<Transaction, String> {
    let mut t=c.query_row("SELECT id,number,total,paid,\"change\",payment_method,customer_name,note,status,created_at,updated_at,pass_through FROM transactions WHERE id=?1 AND deleted_at IS NULL",[id],|r|Ok(Transaction{id:r.get(0)?,number:r.get(1)?,total:r.get(2)?,paid:r.get(3)?,change:r.get(4)?,payment_method:r.get(5)?,customer_name:r.get(6)?,note:r.get(7)?,status:r.get(8)?,created_at:r.get(9)?,updated_at:r.get(10)?,pass_through:r.get(11)?,items:None,transfers:None})).map_err(|e|e.to_string())?;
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
        let mut q = c.prepare("SELECT id,transaction_id,kind,amount,fee,note FROM transfer_entries WHERE transaction_id=?1 AND deleted_at IS NULL ORDER BY rowid").map_err(|e| e.to_string())?;
        t.transfers = Some(q.query_map([id], |r| Ok(TransferEntry { id:r.get(0)?, transaction_id:r.get(1)?, kind:r.get(2)?, amount:r.get(3)?, fee:r.get(4)?, note:r.get(5)? })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e| e.to_string())?);
    }
    Ok(t)
}

pub fn transaction_create_db(
    c: &mut rusqlite::Connection,
    input: CreateInput,
) -> Result<Transaction, String> {
    if !["tunai", "transfer", "qris"].contains(&input.payment_method.as_str())
        || (input.items.is_empty() && input.transfers.is_empty())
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
    let mut total: i64 = 0;
    let mut pass_through: i64 = 0;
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
        total = total.checked_add(sub).ok_or("Total transaksi terlalu besar")?;
        lines.push((line.service_id.clone(), name, unit, line.qty, price, sub));
    }
    for line in &input.transfers {
        if !["transfer_bank", "tarik_tunai", "topup_ewallet", "bayar_tagihan", "lainnya"].contains(&line.kind.as_str()) { return Err("Jenis transfer tidak valid".into()); }
        if line.amount <= 0 { return Err("Nominal transfer harus lebih dari nol".into()); }
        if line.fee < 0 { return Err("Biaya admin tidak boleh negatif".into()); }
        if line.note.as_ref().is_some_and(|n| n.trim().chars().count() > 200) { return Err("Catatan transfer maksimal 200 karakter".into()); }
        pass_through = pass_through.checked_add(line.amount).ok_or("Total transaksi terlalu besar")?;
        total = total.checked_add(line.amount).and_then(|v| v.checked_add(line.fee)).ok_or("Total transaksi terlalu besar")?;
    }
    if input.paid < total {
        return Err("Uang dibayar kurang dari total".into());
    }
    tx.execute("INSERT INTO transactions(id,number,total,paid,\"change\",payment_method,customer_name,note,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'selesai',?9,?9)",rusqlite::params![id,number,total,input.paid,input.paid-total,input.payment_method,input.customer_name,input.note,stamp]).map_err(|e|e.to_string())?;
    tx.execute("UPDATE transactions SET pass_through=?1 WHERE id=?2", rusqlite::params![pass_through,id]).map_err(|e| e.to_string())?;
    for line in &input.transfers {
        let note = line.note.as_deref().map(str::trim).filter(|v| !v.is_empty());
        tx.execute("INSERT INTO transfer_entries(id,transaction_id,kind,amount,fee,note,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?7)", rusqlite::params![db::id(),id,line.kind,line.amount,line.fee,note,stamp]).map_err(|e| e.to_string())?;
    }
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
            crate::stock::keluar_transaksi(&tx, &item, per * qty as f64, &id)?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    get(c, &id, true)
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
                // Nilai negatif berarti tanpa batas di SQLite.
                filter.limit.unwrap_or(-1)
            ],
            |r| r.get::<_, String>(0),
        )
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    ids.iter().map(|id| get(c, id, false)).collect()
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
    for (item, qty) in &rows {
        crate::stock::catat(
            &tx,
            item,
            "in",
            *qty,
            Some("Pengembalian transaksi batal"),
            Some(&id),
        )?
    }
    crate::modal::kembalikan(&tx, &id, &rows)?;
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
