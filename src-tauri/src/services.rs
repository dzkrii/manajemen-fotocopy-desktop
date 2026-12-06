use crate::{AppDb, db};
use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PriceTier {
    #[serde(default)]
    pub id: String,
    pub min_qty: i64,
    pub price: i64,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StockUsage {
    #[serde(default)]
    pub id: String,
    pub stock_item_id: String,
    pub qty_per_unit: f64,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub id: String,
    pub name: String,
    pub category: String,
    pub unit: String,
    pub price: i64,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
    pub tiers: Vec<PriceTier>,
    pub stock_usage: Vec<StockUsage>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInput {
    pub id: Option<String>,
    pub name: String,
    pub category: String,
    pub unit: String,
    pub price: i64,
    pub active: bool,
    #[serde(default)]
    pub tiers: Vec<PriceTier>,
    #[serde(default)]
    pub stock_usage: Vec<StockUsage>,
}
#[tauri::command]
pub fn services_list(
    include_inactive: bool,
    state: State<'_, AppDb>,
) -> Result<Vec<Service>, String> {
    let c = db::conn(&state)?;
    services_list_db(&c, include_inactive)
}
pub fn services_list_db(
    c: &rusqlite::Connection,
    include_inactive: bool,
) -> Result<Vec<Service>, String> {
    let mut q=c.prepare("SELECT id,name,category,unit,price,active,created_at,updated_at FROM services WHERE deleted_at IS NULL AND (?1 OR active=1) ORDER BY name").map_err(|e|e.to_string())?;
    let rows = q
        .query_map([include_inactive], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, bool>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        let (id, name, category, unit, price, active, created_at, updated_at) =
            row.map_err(|e| e.to_string())?;
        let tiers = {
            let mut s=c.prepare("SELECT id,min_qty,price FROM service_price_tiers WHERE service_id=?1 AND deleted_at IS NULL ORDER BY min_qty").map_err(|e|e.to_string())?;
            s.query_map([&id], |r| {
                Ok(PriceTier {
                    id: r.get(0)?,
                    min_qty: r.get(1)?,
                    price: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
        };
        let stock_usage = {
            let mut s=c.prepare("SELECT id,stock_item_id,qty_per_unit FROM service_stock_usage WHERE service_id=?1 AND deleted_at IS NULL").map_err(|e|e.to_string())?;
            s.query_map([&id], |r| {
                Ok(StockUsage {
                    id: r.get(0)?,
                    stock_item_id: r.get(1)?,
                    qty_per_unit: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
        };
        out.push(Service {
            id,
            name,
            category,
            unit,
            price,
            active,
            created_at,
            updated_at,
            tiers,
            stock_usage,
        });
    }
    Ok(out)
}
#[tauri::command]
pub fn service_save(input: ServiceInput, state: State<'_, AppDb>) -> Result<Service, String> {
    let c = db::conn(&state)?;
    service_save_db(&c, input)
}
pub fn service_save_db(c: &rusqlite::Connection, input: ServiceInput) -> Result<Service, String> {
    let stamp = db::now();
    let sid = input.id.unwrap_or_else(db::id);
    let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute("INSERT INTO services(id,name,category,unit,price,active,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?7) ON CONFLICT(id) DO UPDATE SET name=excluded.name,category=excluded.category,unit=excluded.unit,price=excluded.price,active=excluded.active,updated_at=excluded.updated_at",rusqlite::params![sid,input.name,input.category,input.unit,input.price,input.active,stamp]).map_err(|e|e.to_string())?;
    tx.execute("UPDATE service_price_tiers SET deleted_at=?1,updated_at=?1 WHERE service_id=?2 AND deleted_at IS NULL",rusqlite::params![stamp,sid]).map_err(|e|e.to_string())?;
    for t in input.tiers {
        tx.execute("INSERT INTO service_price_tiers(id,service_id,min_qty,price,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?5)",rusqlite::params![db::id(),sid,t.min_qty,t.price,stamp]).map_err(|e|e.to_string())?;
    }
    tx.execute("UPDATE service_stock_usage SET deleted_at=?1,updated_at=?1 WHERE service_id=?2 AND deleted_at IS NULL",rusqlite::params![stamp,sid]).map_err(|e|e.to_string())?;
    for u in input.stock_usage {
        tx.execute("INSERT INTO service_stock_usage(id,service_id,stock_item_id,qty_per_unit,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?5)",rusqlite::params![db::id(),sid,u.stock_item_id,u.qty_per_unit,stamp]).map_err(|e|e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    services_list_db(c, true)?
        .into_iter()
        .find(|s| s.id == sid)
        .ok_or_else(|| "Layanan tidak ditemukan".into())
}
#[tauri::command]
pub fn service_delete(id: String, state: State<'_, AppDb>) -> Result<(), String> {
    let c = db::conn(&state)?;
    c.execute(
        "UPDATE services SET deleted_at=?1,updated_at=?1 WHERE id=?2 AND deleted_at IS NULL",
        rusqlite::params![db::now(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
