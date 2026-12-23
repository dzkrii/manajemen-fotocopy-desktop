use crate::db;
use crate::modal::{self, BatchCostInput};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct StockItem {
    pub id: String,
    pub name: String,
    pub unit: String,
    pub qty: f64,
    pub min_qty: f64,
    pub is_low: bool,
    /// Modal per satuan barang yang akan terjual berikutnya.
    #[serde(default)]
    pub unit_cost: Option<f64>,
    /// Ada barang (tersisa atau sudah terjual) yang harga modalnya belum diisi.
    #[serde(default)]
    pub cost_missing: bool,
    pub created_at: String,
    pub updated_at: String,
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StockItemInput {
    pub id: Option<String>,
    pub name: String,
    pub unit: String,
    pub qty: f64,
    pub min_qty: f64,
    /// Total harga beli stok awal; hanya untuk barang baru.
    #[serde(default)]
    pub total_cost: Option<i64>,
    /// Harga modal yang diisi atau dikoreksi; hanya untuk barang yang sudah ada.
    #[serde(default)]
    pub batch_costs: Vec<BatchCostInput>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMovement {
    pub id: String,
    pub stock_item_id: String,
    pub r#type: String,
    pub qty: f64,
    pub note: Option<String>,
    pub transaction_id: Option<String>,
    pub created_at: String,
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MoveInput {
    pub stock_item_id: String,
    pub r#type: String,
    pub qty: f64,
    pub note: Option<String>,
    /// Total harga beli; hanya untuk barang masuk.
    #[serde(default)]
    pub total_cost: Option<i64>,
}
/// Kolom untuk [`dari_baris`]; tambahkan syarat dengan `AND`.
pub(crate) const PILIH_BARANG: &str = "SELECT i.id,i.name,i.unit,i.qty,i.min_qty,i.created_at,i.updated_at,(SELECT b.total_cost/b.qty_in FROM stock_batches b WHERE b.stock_item_id=i.id AND b.deleted_at IS NULL AND b.qty_left>1e-6 ORDER BY b.received_at,b.rowid LIMIT 1),EXISTS(SELECT 1 FROM stock_batches b WHERE b.stock_item_id=i.id AND b.deleted_at IS NULL AND b.total_cost IS NULL AND (b.qty_left>1e-6 OR EXISTS(SELECT 1 FROM stock_batch_usages u WHERE u.batch_id=b.id AND u.transaction_id IS NOT NULL AND u.deleted_at IS NULL))) FROM stock_items i WHERE i.deleted_at IS NULL";
pub(crate) fn dari_baris(r: &rusqlite::Row<'_>) -> rusqlite::Result<StockItem> {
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
        unit_cost: r.get(7)?,
        cost_missing: r.get(8)?,
    })
}
pub fn get(c: &rusqlite::Connection, id: &str) -> Result<StockItem, String> {
    c.query_row(&format!("{PILIH_BARANG} AND i.id=?1"), [id], dari_baris)
        .map_err(|e| e.to_string())
}
pub fn stock_list_db(c: &rusqlite::Connection) -> Result<Vec<StockItem>, String> {
    let mut q = c
        .prepare(&format!("{PILIH_BARANG} ORDER BY i.name"))
        .map_err(|e| e.to_string())?;
    let rows = q.query_map([], dari_baris).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

pub fn stock_save_db(c: &rusqlite::Connection, input: StockItemInput) -> Result<StockItem, String> {
    modal::periksa_total(input.total_cost)?;
    modal::atomik(c, |c| simpan(c, input))
}
fn simpan(c: &rusqlite::Connection, input: StockItemInput) -> Result<StockItem, String> {
    let stamp = db::now();
    if let Some(id) = input.id {
        c.execute("UPDATE stock_items SET name=?1,unit=?2,min_qty=?3,updated_at=?4 WHERE id=?5 AND deleted_at IS NULL", rusqlite::params![input.name,input.unit,input.min_qty,stamp,id]).map_err(|e|e.to_string())?;
        for modal_baru in &input.batch_costs {
            modal::ubah_modal(c, &id, modal_baru)?;
        }
        return get(c, &id);
    }
    let id = db::id();
    c.execute("INSERT INTO stock_items(id,name,unit,qty,min_qty,created_at,updated_at) VALUES(?1,?2,?3,0,?4,?5,?5)",rusqlite::params![id,input.name,input.unit,input.min_qty,stamp]).map_err(|e|e.to_string())?;
    if input.qty > 0.0 {
        catat(c, &id, "in", input.qty, Some("Stok awal"), None)?;
        modal::tambah(c, &id, input.qty, input.total_cost, &stamp)?;
    }
    get(c, &id)
}
pub fn stock_delete_db(id: String, c: &rusqlite::Connection) -> Result<(), String> {
    c.execute(
        "UPDATE stock_items SET deleted_at=?1,updated_at=?1 WHERE id=?2",
        rusqlite::params![db::now(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
/// Mencatat pergerakan barang keluar untuk transaksi beserta modal yang terpakai.
pub(crate) fn keluar_transaksi(
    c: &rusqlite::Connection,
    item: &str,
    qty: f64,
    trx: &str,
) -> Result<(), String> {
    catat(c, item, "out", qty, Some("Pemakaian transaksi"), Some(trx))?;
    modal::pakai(c, item, qty, Some(trx))
}
/// Mengubah jumlah stok dan riwayatnya saja; kelompok modal diurus pemanggil.
pub(crate) fn catat(
    c: &rusqlite::Connection,
    item: &str,
    kind: &str,
    qty: f64,
    note: Option<&str>,
    trx: Option<&str>,
) -> Result<(), String> {
    let stamp = db::now();
    if kind == "adjust" {
        if qty < 0.0 || !qty.is_finite() {
            return Err("Stok tidak boleh negatif".into());
        }
        let current: f64 = c
            .query_row(
                "SELECT qty FROM stock_items WHERE id=?1 AND deleted_at IS NULL",
                [item],
                |r| r.get(0),
            )
            .map_err(|_| "Barang stok tidak ditemukan".to_string())?;
        let delta = qty - current;
        c.execute(
            "UPDATE stock_items SET qty=?1,updated_at=?2 WHERE id=?3 AND deleted_at IS NULL",
            rusqlite::params![qty, stamp, item],
        )
        .map_err(|e| e.to_string())?;
        c.execute("INSERT INTO stock_movements(id,stock_item_id,type,qty,note,transaction_id,created_at,updated_at) VALUES(?1,?2,'adjust',?3,?4,?5,?6,?6)", rusqlite::params![db::id(),item,delta,note,trx,stamp]).map_err(|e| e.to_string())?;
        return Ok(());
    } else {
        if qty <= 0.0 || !qty.is_finite() {
            return Err("Jumlah pergerakan stok harus lebih dari nol".into());
        }
        match kind {
            "in" | "out" => {}
            _ => return Err("Jenis pergerakan stok tidak valid".into()),
        }
        let changed = if kind == "out" {
            c.execute("UPDATE stock_items SET qty=qty-?1,updated_at=?2 WHERE id=?3 AND deleted_at IS NULL AND qty>=?1", rusqlite::params![qty, stamp, item])
        } else {
            c.execute("UPDATE stock_items SET qty=qty+?1,updated_at=?2 WHERE id=?3 AND deleted_at IS NULL", rusqlite::params![qty, stamp, item])
        }.map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("Stok tidak cukup atau barang tidak ditemukan".into());
        }
    }
    c.execute("INSERT INTO stock_movements(id,stock_item_id,type,qty,note,transaction_id,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?7)",rusqlite::params![db::id(),item,kind,qty,note,trx,stamp]).map_err(|e|e.to_string())?;
    Ok(())
}
pub fn stock_move_db(input: MoveInput, c: &rusqlite::Connection) -> Result<StockItem, String> {
    modal::periksa_total(input.total_cost)?;
    modal::atomik(c, |c| {
        let item = input.stock_item_id.as_str();
        let sebelum = get(c, item)
            .map_err(|_| "Barang stok tidak ditemukan".to_string())?
            .qty;
        let kind = input.r#type.as_str();
        catat(c, item, kind, input.qty, input.note.as_deref(), None)?;
        match kind {
            "in" => {
                modal::tambah(c, item, input.qty, input.total_cost, &db::now())?;
            }
            "out" => modal::pakai(c, item, input.qty, None)?,
            _ if input.qty > sebelum => modal::tambah_koreksi(c, item, input.qty - sebelum)?,
            _ if input.qty < sebelum => modal::pakai(c, item, sebelum - input.qty, None)?,
            _ => {}
        }
        get(c, item)
    })
}
pub fn stock_movements_list_db(
    stock_item_id: Option<String>,
    limit: Option<i64>,
    c: &rusqlite::Connection,
) -> Result<Vec<StockMovement>, String> {
    let mut q=c.prepare("SELECT id,stock_item_id,type,qty,note,transaction_id,created_at FROM stock_movements WHERE deleted_at IS NULL AND (?1 IS NULL OR stock_item_id=?1) ORDER BY created_at DESC LIMIT ?2").map_err(|e|e.to_string())?;
    let rows = q
        .query_map(
            rusqlite::params![stock_item_id, limit.unwrap_or(100)],
            |r| {
                Ok(StockMovement {
                    id: r.get(0)?,
                    stock_item_id: r.get(1)?,
                    r#type: r.get(2)?,
                    qty: r.get(3)?,
                    note: r.get(4)?,
                    transaction_id: r.get(5)?,
                    created_at: r.get(6)?,
                })
            },
        )
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}
