use crate::{AppDb, db};
use serde::{Deserialize, Serialize};
use tauri::State;
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StockItem {
    pub id: String,
    pub name: String,
    pub unit: String,
    pub qty: f64,
    pub min_qty: f64,
    pub is_low: bool,
    pub created_at: String,
    pub updated_at: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockItemInput {
    pub id: Option<String>,
    pub name: String,
    pub unit: String,
    pub qty: f64,
    pub min_qty: f64,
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
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveInput {
    pub stock_item_id: String,
    pub r#type: String,
    pub qty: f64,
    pub note: Option<String>,
}
pub fn get(c: &rusqlite::Connection, id: &str) -> Result<StockItem, String> {
    c.query_row("SELECT id,name,unit,qty,min_qty,created_at,updated_at FROM stock_items WHERE id=?1 AND deleted_at IS NULL",[id],|r|{let qty:f64=r.get(3)?;let min_qty:f64=r.get(4)?;Ok(StockItem{id:r.get(0)?,name:r.get(1)?,unit:r.get(2)?,qty,min_qty,is_low:qty<=min_qty,created_at:r.get(5)?,updated_at:r.get(6)?})}).map_err(|e|e.to_string())
}
#[tauri::command]
pub fn stock_list(state: State<'_, AppDb>) -> Result<Vec<StockItem>, String> {
    let c = db::conn(&state)?;
    let mut q=c.prepare("SELECT id,name,unit,qty,min_qty,created_at,updated_at FROM stock_items WHERE deleted_at IS NULL ORDER BY name").map_err(|e|e.to_string())?;
    let rows = q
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
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn stock_save(input: StockItemInput, state: State<'_, AppDb>) -> Result<StockItem, String> {
    let c = db::conn(&state)?;
    stock_save_db(&c, input)
}
pub fn stock_save_db(c: &rusqlite::Connection, input: StockItemInput) -> Result<StockItem, String> {
    let stamp = db::now();
    if let Some(id) = input.id {
        c.execute("UPDATE stock_items SET name=?1,unit=?2,min_qty=?3,updated_at=?4 WHERE id=?5 AND deleted_at IS NULL", rusqlite::params![input.name,input.unit,input.min_qty,stamp,id]).map_err(|e|e.to_string())?;
        return get(c, &id);
    }
    let id = db::id();
    c.execute("INSERT INTO stock_items(id,name,unit,qty,min_qty,created_at,updated_at) VALUES(?1,?2,?3,0,?4,?5,?5)",rusqlite::params![id,input.name,input.unit,input.min_qty,stamp]).map_err(|e|e.to_string())?;
    if input.qty > 0.0 {
        movement(c, &id, "in", input.qty, Some("Stok awal"), None)?;
    }
    get(c, &id)
}
#[tauri::command]
pub fn stock_delete(id: String, state: State<'_, AppDb>) -> Result<(), String> {
    let c = db::conn(&state)?;
    c.execute(
        "UPDATE stock_items SET deleted_at=?1,updated_at=?1 WHERE id=?2",
        rusqlite::params![db::now(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn movement(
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
#[tauri::command]
pub fn stock_move(input: MoveInput, state: State<'_, AppDb>) -> Result<StockItem, String> {
    let c = db::conn(&state)?;
    movement(
        &c,
        &input.stock_item_id,
        &input.r#type,
        input.qty,
        input.note.as_deref(),
        None,
    )?;
    get(&c, &input.stock_item_id)
}
#[tauri::command]
pub fn stock_movements_list(
    stock_item_id: Option<String>,
    limit: Option<i64>,
    state: State<'_, AppDb>,
) -> Result<Vec<StockMovement>, String> {
    let c = db::conn(&state)?;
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
