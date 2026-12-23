//! Harga modal per kelompok barang masuk, dipakai mulai dari kelompok tertua (FIFO).
//!
//! `total_cost` bernilai `NULL` selama harga belinya belum diisi. Modal pemakaian selalu dihitung
//! dari kelompoknya, sehingga mengisi harga beli belakangan ikut melengkapi laba penjualan lama.

use crate::db;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Selisih pembulatan pecahan yang dianggap nol.
const NOL: f64 = 1e-6;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StockBatch {
    pub id: String,
    pub received_at: String,
    pub qty_in: f64,
    pub qty_left: f64,
    pub unit_cost: Option<f64>,
}

/// Harga modal per satuan yang diisi atau dikoreksi pengguna untuk satu kelompok.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BatchCostInput {
    pub id: String,
    pub unit_cost: f64,
}

/// Modal barang yang terjual pada satu periode.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SalesCost {
    pub cost: i64,
    /// Transaksi yang sebagian bahannya belum punya harga modal.
    pub incomplete: i64,
}

fn galat(e: rusqlite::Error) -> String {
    e.to_string()
}

/// Menjalankan `f` dalam transaksi baru, atau ikut transaksi pemanggil bila sudah ada.
pub(crate) fn atomik<T>(
    c: &Connection,
    f: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
    if !c.is_autocommit() {
        return f(c);
    }
    let tx = c.unchecked_transaction().map_err(galat)?;
    let hasil = f(&tx)?;
    tx.commit().map_err(galat)?;
    Ok(hasil)
}

pub(crate) fn periksa_total(total_cost: Option<i64>) -> Result<(), String> {
    match total_cost {
        Some(v) if v < 0 => Err("Harga beli tidak boleh negatif".into()),
        _ => Ok(()),
    }
}

/// Total harga beli dari harga per satuan, dibulatkan ke rupiah.
pub(crate) fn total_dari_satuan(unit_cost: f64, qty: f64) -> Result<i64, String> {
    let total = (unit_cost * qty).round();
    if !(0.0..=9e15).contains(&total) || unit_cost < 0.0 {
        return Err("Harga modal tidak valid".into());
    }
    Ok(total as i64)
}

pub(crate) fn tambah(
    c: &Connection,
    item: &str,
    qty: f64,
    total_cost: Option<i64>,
    received_at: &str,
) -> Result<String, String> {
    let id = db::id();
    c.execute(
        "INSERT INTO stock_batches(id,stock_item_id,qty_in,qty_left,total_cost,received_at,created_at,updated_at) VALUES(?1,?2,?3,?3,?4,?5,?6,?6)",
        params![id, item, qty, total_cost, received_at, db::now()],
    )
    .map_err(galat)?;
    Ok(id)
}

/// Barang yang ditemukan lebih saat hitung fisik memakai harga modal terakhir yang diketahui.
pub(crate) fn tambah_koreksi(c: &Connection, item: &str, qty: f64) -> Result<(), String> {
    let unit: Option<f64> = c
        .query_row(
            "SELECT total_cost/qty_in FROM stock_batches WHERE stock_item_id=?1 AND total_cost IS NOT NULL AND deleted_at IS NULL ORDER BY received_at DESC,rowid DESC LIMIT 1",
            [item],
            |r| r.get(0),
        )
        .optional()
        .map_err(galat)?;
    let total = unit.map(|u| total_dari_satuan(u, qty)).transpose()?;
    tambah(c, item, qty, total, &db::now())?;
    Ok(())
}

/// Mengambil `qty` dari kelompok tertua lebih dulu dan mencatat pemakaiannya.
pub(crate) fn pakai(c: &Connection, item: &str, qty: f64, trx: Option<&str>) -> Result<(), String> {
    let mut q = c
        .prepare("SELECT id,qty_left FROM stock_batches WHERE stock_item_id=?1 AND qty_left>?2 AND deleted_at IS NULL ORDER BY received_at,rowid")
        .map_err(galat)?;
    let kelompok = q
        .query_map(params![item, NOL], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))
        })
        .map_err(galat)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(galat)?;
    drop(q);
    let stamp = db::now();
    let mut butuh = qty;
    for (id, sisa) in kelompok {
        if butuh <= NOL {
            return Ok(());
        }
        let ambil = butuh.min(sisa);
        kurangi(c, &id, ambil, trx, &stamp)?;
        butuh -= ambil;
    }
    if butuh > NOL {
        // Stok tanpa catatan kelompok tetap dihitung, sebagai barang yang modalnya belum diisi.
        let id = tambah(c, item, butuh, None, &stamp)?;
        kurangi(c, &id, butuh, trx, &stamp)?;
    }
    Ok(())
}

fn kurangi(
    c: &Connection,
    batch: &str,
    qty: f64,
    trx: Option<&str>,
    stamp: &str,
) -> Result<(), String> {
    c.execute(
        "UPDATE stock_batches SET qty_left=CASE WHEN qty_left-?1<=?2 THEN 0 ELSE qty_left-?1 END,updated_at=?3 WHERE id=?4",
        params![qty, NOL, stamp, batch],
    )
    .map_err(galat)?;
    c.execute(
        "INSERT INTO stock_batch_usages(id,batch_id,transaction_id,qty,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?5)",
        params![db::id(), batch, trx, qty, stamp],
    )
    .map_err(galat)?;
    Ok(())
}

/// Mengembalikan barang transaksi batal ke kelompok asalnya. `keluar` berisi seluruh barang yang
/// tadinya keluar; bagian yang tidak punya catatan kelompok kembali sebagai stok tanpa modal.
pub(crate) fn kembalikan(
    c: &Connection,
    trx: &str,
    keluar: &[(String, f64)],
) -> Result<(), String> {
    let mut q = c
        .prepare("SELECT u.id,u.batch_id,b.stock_item_id,u.qty FROM stock_batch_usages u JOIN stock_batches b ON b.id=u.batch_id WHERE u.transaction_id=?1 AND u.deleted_at IS NULL")
        .map_err(galat)?;
    let pemakaian = q
        .query_map([trx], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, f64>(3)?,
            ))
        })
        .map_err(galat)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(galat)?;
    drop(q);
    let stamp = db::now();
    let mut sisa: HashMap<&str, f64> = HashMap::new();
    for (item, qty) in keluar {
        *sisa.entry(item).or_default() += qty;
    }
    for (id, batch, item, qty) in &pemakaian {
        c.execute(
            "UPDATE stock_batches SET qty_left=min(qty_in,qty_left+?1),updated_at=?2 WHERE id=?3",
            params![qty, stamp, batch],
        )
        .map_err(galat)?;
        c.execute(
            "UPDATE stock_batch_usages SET deleted_at=?1,updated_at=?1 WHERE id=?2",
            params![stamp, id],
        )
        .map_err(galat)?;
        if let Some(s) = sisa.get_mut(item.as_str()) {
            *s -= qty;
        }
    }
    let waktu: String = c
        .query_row(
            "SELECT created_at FROM transactions WHERE id=?1",
            [trx],
            |r| r.get(0),
        )
        .map_err(galat)?;
    for (item, qty) in sisa {
        if qty > NOL {
            tambah(c, item, qty, None, &waktu)?;
        }
    }
    Ok(())
}

/// Kelompok yang masih bersisa, ditambah yang sudah terjual tetapi modalnya belum diisi.
pub fn stock_batches_db(c: &Connection, item: &str) -> Result<Vec<StockBatch>, String> {
    let mut q = c
        .prepare("SELECT b.id,b.received_at,b.qty_in,b.qty_left,b.total_cost/b.qty_in FROM stock_batches b WHERE b.stock_item_id=?1 AND b.deleted_at IS NULL AND (b.qty_left>?2 OR (b.total_cost IS NULL AND EXISTS(SELECT 1 FROM stock_batch_usages u WHERE u.batch_id=b.id AND u.transaction_id IS NOT NULL AND u.deleted_at IS NULL))) ORDER BY b.received_at,b.rowid")
        .map_err(galat)?;
    q.query_map(params![item, NOL], |r| {
        Ok(StockBatch {
            id: r.get(0)?,
            received_at: r.get(1)?,
            qty_in: r.get(2)?,
            qty_left: r.get(3)?,
            unit_cost: r.get(4)?,
        })
    })
    .map_err(galat)?
    .collect::<Result<Vec<_>, _>>()
    .map_err(galat)
}

pub(crate) fn ubah_modal(c: &Connection, item: &str, input: &BatchCostInput) -> Result<(), String> {
    let qty: f64 = c
        .query_row(
            "SELECT qty_in FROM stock_batches WHERE id=?1 AND stock_item_id=?2 AND deleted_at IS NULL",
            [&input.id, item],
            |r| r.get(0),
        )
        .map_err(|_| "Data barang masuk tidak ditemukan".to_string())?;
    c.execute(
        "UPDATE stock_batches SET total_cost=?1,updated_at=?2 WHERE id=?3",
        params![
            total_dari_satuan(input.unit_cost, qty)?,
            db::now(),
            input.id
        ],
    )
    .map_err(galat)?;
    Ok(())
}

/// Mengisi modal kelompok yang masih kosong. Modal yang sudah tercatat tidak diubah.
pub(crate) fn lengkapi(c: &Connection, item: &str, unit_cost: f64) -> Result<(), String> {
    for b in stock_batches_db(c, item)? {
        if b.unit_cost.is_none() {
            ubah_modal(
                c,
                item,
                &BatchCostInput {
                    id: b.id,
                    unit_cost,
                },
            )?;
        }
    }
    Ok(())
}

/// Modal barang terjual dari transaksi selesai dengan `start <= created_at < end`.
pub(crate) fn modal_terjual(c: &Connection, start: &str, end: &str) -> Result<SalesCost, String> {
    let cost: f64 = c
        .query_row(
            "SELECT COALESCE(sum(u.qty*b.total_cost/b.qty_in),0.0) FROM transactions t JOIN stock_batch_usages u ON u.transaction_id=t.id AND u.deleted_at IS NULL JOIN stock_batches b ON b.id=u.batch_id WHERE t.deleted_at IS NULL AND t.status='selesai' AND t.created_at>=?1 AND t.created_at<?2",
            [start, end],
            |r| r.get(0),
        )
        .map_err(galat)?;
    // Transaksi sebelum pencatatan modal punya barang keluar, tetapi tidak punya pemakaian kelompok.
    let incomplete = c
        .query_row(
            "SELECT count(*) FROM transactions t WHERE t.deleted_at IS NULL AND t.status='selesai' AND t.created_at>=?1 AND t.created_at<?2 AND (EXISTS(SELECT 1 FROM stock_batch_usages u JOIN stock_batches b ON b.id=u.batch_id WHERE u.transaction_id=t.id AND u.deleted_at IS NULL AND b.total_cost IS NULL) OR (EXISTS(SELECT 1 FROM stock_movements m WHERE m.transaction_id=t.id AND m.type='out' AND m.deleted_at IS NULL) AND NOT EXISTS(SELECT 1 FROM stock_batch_usages u WHERE u.transaction_id=t.id AND u.deleted_at IS NULL)))",
            [start, end],
            |r| r.get(0),
        )
        .map_err(galat)?;
    Ok(SalesCost {
        cost: cost.round() as i64,
        incomplete,
    })
}

#[cfg(test)]
mod tests;
