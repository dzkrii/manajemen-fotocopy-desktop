#!/usr/bin/env python3
"""Isi database aplikasi dengan data dummy dalam jumlah besar, untuk melihat tampilan saat data banyak.

Pemakaian:
  python3 scripts/seed-dummy-data.py            # cadangkan DB, lalu tambahkan data dummy
  python3 scripts/seed-dummy-data.py --hapus    # hapus HANYA data dummy (id berawalan "dummy-")
  python3 scripts/seed-dummy-data.py --db PATH  # pakai file DB lain

Data dummy ditandai dengan id berawalan "dummy-", jadi data asli tidak tersentuh.
Skema dan aturan mengikuti src-tauri/src (nomor TRX-YYYYMMDD-NNNN, stok keluar per transaksi,
pengembalian stok untuk transaksi batal). Waktu disimpan UTC (RFC 3339), hari mengikuti WIB.
"""
import argparse
import random
import sqlite3
import sys
import uuid
from datetime import datetime, timedelta, timezone
from pathlib import Path

DEFAULT_DB = Path.home() / ".local/share/id.fotocopy.manajemen/fotocopy.db"
WIB = timezone(timedelta(hours=7))
PREFIX = "dummy-"


def new_id() -> str:
    return PREFIX + str(uuid.uuid4())


def iso(dt: datetime) -> str:
    return dt.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%f000+00:00")


# (nama, kategori, satuan, harga, [(min_qty, harga)], aktif)
SERVICES = [
    ("Fotocopy A4 Hitam Putih", "fotocopy", "lembar", 300, [(50, 250), (200, 200)], 1),
    ("Fotocopy F4 Hitam Putih", "fotocopy", "lembar", 350, [(50, 300), (200, 250)], 1),
    ("Fotocopy A3 Hitam Putih", "fotocopy", "lembar", 1000, [(20, 800)], 1),
    ("Fotocopy A4 Warna", "fotocopy", "lembar", 1500, [(20, 1250)], 1),
    ("Fotocopy F4 Warna", "fotocopy", "lembar", 1750, [(20, 1500)], 1),
    ("Fotocopy A3 Warna", "fotocopy", "lembar", 3500, [], 1),
    ("Fotocopy KTP / KK / Kartu", "fotocopy", "lembar", 500, [], 1),
    ("Fotocopy Bolak-Balik A4", "fotocopy", "lembar", 500, [(50, 400)], 1),
    ("Print A4 Hitam Putih", "print", "lembar", 500, [(30, 400), (100, 300)], 1),
    ("Print F4 Hitam Putih", "print", "lembar", 600, [(30, 500)], 1),
    ("Print A4 Warna Biasa", "print", "lembar", 1500, [(20, 1250)], 1),
    ("Print A4 Warna Full", "print", "lembar", 2000, [(20, 1750), (50, 1500)], 1),
    ("Print Foto Glossy A4", "print", "lembar", 8000, [(5, 7000)], 1),
    ("Print Foto 4R", "print", "lembar", 3000, [(10, 2500)], 1),
    ("Print Kertas Kalkir A3", "print", "lembar", 6000, [], 0),
    ("Print Dokumen dari Flashdisk dengan Nama Layanan yang Sangat Panjang Sekali untuk Uji Tampilan", "print", "lembar", 700, [], 1),
    ("Scan Dokumen A4", "scan", "lembar", 2000, [(10, 1500)], 1),
    ("Scan Dokumen A3", "scan", "lembar", 5000, [], 1),
    ("Scan Foto Resolusi Tinggi", "scan", "file", 4000, [], 1),
    ("Jilid Lakban Biasa", "jilid", "jilid", 4000, [], 1),
    ("Jilid Spiral Kawat", "jilid", "jilid", 12000, [(5, 10000)], 1),
    ("Jilid Spiral Plastik", "jilid", "jilid", 10000, [(5, 8500)], 1),
    ("Jilid Hard Cover Skripsi", "jilid", "jilid", 45000, [(3, 40000)], 1),
    ("Jilid Soft Cover", "jilid", "jilid", 15000, [], 1),
    ("Laminating A4 / KTP", "laminating", "lembar", 4000, [(10, 3500)], 1),
    ("Laminating A3", "laminating", "lembar", 8000, [], 1),
    ("Laminating Kartu Nama", "laminating", "lembar", 2500, [(10, 2000)], 1),
    ("Map Plastik Kancing", "atk", "pcs", 5000, [(10, 4500)], 1),
    ("Map Snelhecter", "atk", "pcs", 3000, [(10, 2500)], 1),
    ("Pulpen Standar", "atk", "pcs", 3500, [(12, 3000)], 1),
    ("Buku Tulis 38 Lembar", "atk", "pcs", 6000, [(10, 5500)], 1),
    ("Amplop Coklat F4", "atk", "pcs", 1000, [(50, 800)], 1),
    ("Jasa Edit & Layout Dokumen", "lainnya", "file", 10000, [], 1),
    ("Jasa Ketik per Halaman", "lainnya", "lembar", 8000, [(10, 7000)], 1),
    ("Cetak Banner per Meter", "lainnya", "meter", 35000, [], 1),
    ("Cetak Stiker Vinyl A3", "lainnya", "lembar", 15000, [(5, 12500)], 0),
]

# (nama, satuan, stok awal, minimal)
STOCK = [
    ("Kertas HVS A4 70gr", "lembar", 2400, 500),
    ("Kertas HVS F4 70gr", "lembar", 1250, 500),
    ("Kertas HVS A3 70gr", "lembar", 300, 200),
    ("Kertas Foto Glossy A4", "lembar", 42, 50),
    ("Kertas Foto 4R", "lembar", 180, 50),
    ("Kertas Kalkir A3", "lembar", 40, 20),
    ("Tinta Hitam Printer", "botol", 6, 3),
    ("Tinta Cyan", "botol", 3, 2),
    ("Tinta Magenta", "botol", 2, 2),
    ("Tinta Yellow", "botol", 4, 2),
    ("Toner Hitam Laser", "botol", 4, 2),
    ("Toner Warna Laser (set)", "set", 1.5, 2),
    ("Spiral Kawat A4", "pcs", 35, 20),
    ("Spiral Plastik A4", "pcs", 80, 30),
    ("Lakban Jilid Hitam", "roll", 8, 3),
    ("Cover Hard Cover Hitam", "pcs", 12, 10),
    ("Plastik Laminating A4", "lembar", 180, 50),
    ("Plastik Laminating A3", "lembar", 60, 30),
    ("Map Plastik Kancing", "pcs", 60, 15),
    ("Map Snelhecter", "pcs", 45, 15),
    ("Pulpen Standar", "pcs", 120, 36),
    ("Buku Tulis 38 Lembar", "pcs", 8, 12),
    ("Amplop Coklat F4", "pcs", 300, 100),
    ("Vinyl Stiker A3", "lembar", 25, 10),
    ("Bahan Banner Flexi per Meter", "meter", 30, 10),
]

# nama layanan -> [(nama stok, pemakaian per satuan)]
USAGE = {
    "Fotocopy A4 Hitam Putih": [("Kertas HVS A4 70gr", 1), ("Toner Hitam Laser", 0.001)],
    "Fotocopy F4 Hitam Putih": [("Kertas HVS F4 70gr", 1), ("Toner Hitam Laser", 0.001)],
    "Fotocopy A3 Hitam Putih": [("Kertas HVS A3 70gr", 1), ("Toner Hitam Laser", 0.002)],
    "Fotocopy A4 Warna": [("Kertas HVS A4 70gr", 1), ("Toner Warna Laser (set)", 0.003)],
    "Fotocopy F4 Warna": [("Kertas HVS F4 70gr", 1), ("Toner Warna Laser (set)", 0.003)],
    "Fotocopy KTP / KK / Kartu": [("Kertas HVS A4 70gr", 1)],
    "Print A4 Hitam Putih": [("Kertas HVS A4 70gr", 1), ("Tinta Hitam Printer", 0.002)],
    "Print F4 Hitam Putih": [("Kertas HVS F4 70gr", 1), ("Tinta Hitam Printer", 0.002)],
    "Print A4 Warna Biasa": [("Kertas HVS A4 70gr", 1), ("Tinta Cyan", 0.002), ("Tinta Magenta", 0.002)],
    "Print A4 Warna Full": [("Kertas HVS A4 70gr", 1), ("Tinta Cyan", 0.003), ("Tinta Magenta", 0.003), ("Tinta Yellow", 0.003)],
    "Print Foto Glossy A4": [("Kertas Foto Glossy A4", 1), ("Tinta Cyan", 0.005)],
    "Print Foto 4R": [("Kertas Foto 4R", 1)],
    "Jilid Lakban Biasa": [("Lakban Jilid Hitam", 0.05)],
    "Jilid Spiral Kawat": [("Spiral Kawat A4", 1)],
    "Jilid Spiral Plastik": [("Spiral Plastik A4", 1)],
    "Jilid Hard Cover Skripsi": [("Cover Hard Cover Hitam", 1)],
    "Laminating A4 / KTP": [("Plastik Laminating A4", 1)],
    "Laminating A3": [("Plastik Laminating A3", 1)],
    "Map Plastik Kancing": [("Map Plastik Kancing", 1)],
    "Map Snelhecter": [("Map Snelhecter", 1)],
    "Pulpen Standar": [("Pulpen Standar", 1)],
    "Buku Tulis 38 Lembar": [("Buku Tulis 38 Lembar", 1)],
    "Amplop Coklat F4": [("Amplop Coklat F4", 1)],
    "Cetak Banner per Meter": [("Bahan Banner Flexi per Meter", 1)],
}

CUSTOMERS = [
    None, None, None, None, "Budi Santoso", "Rina Wijaya", "Ahmad Fauzi", "Siti Nurhaliza", "Dewi Lestari",
    "Joko Prasetyo", "Putri Ayu", "Hendra Gunawan", "Maya Sari", "Rizky Ramadhan", "Lina Marlina",
    "CV Maju Jaya Abadi Sentosa Makmur Sejahtera Bersama", "Ibu Kantin Sekolah", "Bapak RT 05",
    "Mahasiswa Skripsi", "Wawan", "Eko", "Tri", "Yuni",
]
NOTES = [
    None, None, None, None, None, None, None, "Ambil jam 3 sore", "Minta dijilid rapi", "Sudah DP", "Langganan",
    "Warna dicek dulu sebelum cetak", "File dari email, 3 dokumen berbeda, minta urut sesuai nomor halaman",
]
CANCEL_REASONS = ["salah input jumlah", "pelanggan batal", "salah pilih layanan", "file tidak jadi dicetak"]
ADJUST_NOTES = ["Hasil hitung ulang rak", "Koreksi stok opname", "Barang rusak dibuang", "Selisih hitung gudang"]


def seed(db_path: Path, days: int, per_day_max: int, rng: random.Random) -> None:
    conn = sqlite3.connect(db_path, timeout=30)
    conn.execute("PRAGMA foreign_keys=OFF")
    conn.isolation_level = None
    conn.execute("BEGIN IMMEDIATE")
    try:
        if conn.execute("SELECT count(*) FROM services WHERE id LIKE 'dummy-%'").fetchone()[0]:
            sys.exit("Data dummy sudah ada. Jalankan dengan --hapus lebih dulu untuk mengulang.")

        now = datetime.now(WIB)
        t0 = iso(now - timedelta(days=days + 2))

        service_ids: dict[str, str] = {}
        service_rows = {}
        for name, cat, unit, price, tiers, active in SERVICES:
            sid = new_id()
            service_ids[name] = sid
            service_rows[name] = (sid, name, unit, price, sorted(tiers), active)
            conn.execute(
                "INSERT INTO services(id,name,category,unit,price,active,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?)",
                (sid, name, cat, unit, price, active, t0, t0),
            )
            for min_qty, tier_price in tiers:
                conn.execute(
                    "INSERT INTO service_price_tiers(id,service_id,min_qty,price,created_at,updated_at) VALUES(?,?,?,?,?,?)",
                    (new_id(), sid, min_qty, tier_price, t0, t0),
                )

        stock_ids: dict[str, str] = {}
        stock_qty: dict[str, float] = {}
        for name, unit, qty, min_qty in STOCK:
            iid = new_id()
            stock_ids[name] = iid
            stock_qty[iid] = float(qty)
            conn.execute(
                "INSERT INTO stock_items(id,name,unit,qty,min_qty,created_at,updated_at) VALUES(?,?,?,?,?,?,?)",
                (iid, name, unit, 0.0, float(min_qty), t0, t0),
            )

        for sname, usages in USAGE.items():
            for stname, per in usages:
                conn.execute(
                    "INSERT INTO service_stock_usage(id,service_id,stock_item_id,qty_per_unit,created_at,updated_at) VALUES(?,?,?,?,?,?)",
                    (new_id(), service_ids[sname], stock_ids[stname], per, t0, t0),
                )

        # Stok akan dihitung ulang dari pergerakan; mulai dari 0 lalu tambah "Stok awal".
        # Kita simpan target akhir = stok awal di STOCK, jadi stok awal sebenarnya = target + pemakaian bersih.
        movements = []  # (item_id, type, qty, note, trx_id, when)
        net_use: dict[str, float] = {iid: 0.0 for iid in stock_ids.values()}

        active_services = [r for r in service_rows.values() if r[5] == 1]
        weights = [3 if r[2] == "lembar" else 1 for r in active_services]
        seq_by_day: dict[str, int] = {}
        trx_count = 0
        item_count = 0

        for d in range(days, -1, -1):
            day = (now - timedelta(days=d)).replace(hour=0, minute=0, second=0, microsecond=0)
            weekday = day.weekday()
            n = rng.randint(3, per_day_max) if weekday < 5 else rng.randint(1, max(2, per_day_max // 2))
            if weekday == 6 and rng.random() < 0.6:
                n = rng.randint(0, 2)
            if d == 0:
                n = min(n, max(2, int(now.hour * 0.7)))
            times = sorted(rng.randint(8 * 60, 20 * 60 - 1) for _ in range(n))
            for minute in times:
                when = day + timedelta(minutes=minute, seconds=rng.randint(0, 59))
                if when > now:
                    continue
                lines = []
                for sv in rng.choices(active_services, weights=weights, k=rng.choice([1, 1, 1, 2, 2, 3, 4])):
                    sid, name, unit, base, tiers, _ = sv
                    if any(l[0] == sid for l in lines):
                        continue
                    if unit == "lembar":
                        qty = rng.choice([1, 2, 3, 5, 10, 10, 20, 25, 50, 60, 100, 150, 250])
                    elif unit == "meter":
                        qty = rng.choice([1, 2, 3])
                    else:
                        qty = rng.choice([1, 1, 1, 2, 3, 5, 10, 12])
                    price = base
                    for min_qty, tp in tiers:
                        if qty >= min_qty:
                            price = tp
                    lines.append((sid, name, unit, qty, price, price * qty))
                if not lines:
                    continue
                total = sum(l[5] for l in lines)
                method = rng.choices(["tunai", "transfer", "qris"], [60, 15, 25])[0]
                if method == "tunai":
                    paid = max(total, ((total + 4999) // 5000) * 5000 + rng.choice([0, 0, 0, 5000, 10000, 50000]))
                else:
                    paid = total
                number_day = when.strftime("%Y%m%d")
                seq = seq_by_day.get(number_day, 0) + 1
                seq_by_day[number_day] = seq
                number = f"TRX-{number_day}-{seq:04d}"
                trx_id = new_id()
                stamp = iso(when)
                cancelled = rng.random() < 0.07 and d > 0
                note = rng.choice(NOTES)
                if cancelled:
                    reason = rng.choice(CANCEL_REASONS)
                    note = f"{note} | Alasan batal: {reason}" if note else f"Alasan batal: {reason}"
                conn.execute(
                    'INSERT INTO transactions(id,number,total,paid,"change",payment_method,customer_name,note,status,created_at,updated_at) '
                    "VALUES(?,?,?,?,?,?,?,?,?,?,?)",
                    (trx_id, number, total, paid, paid - total, method, rng.choice(CUSTOMERS), note,
                     "batal" if cancelled else "selesai", stamp, iso(when + timedelta(minutes=5)) if cancelled else stamp),
                )
                for sid, name, unit, qty, price, sub in lines:
                    conn.execute(
                        "INSERT INTO transaction_items(id,transaction_id,service_id,name_snapshot,unit_snapshot,qty,unit_price,subtotal,created_at,updated_at) "
                        "VALUES(?,?,?,?,?,?,?,?,?,?)",
                        (new_id(), trx_id, sid, name, unit, qty, price, sub, stamp, stamp),
                    )
                    item_count += 1
                    for stname, per in USAGE.get(name, []):
                        iid = stock_ids[stname]
                        use = round(per * qty, 6)
                        movements.append((iid, "out", use, "Pemakaian transaksi", trx_id, when))
                        net_use[iid] += use
                        if cancelled:
                            movements.append((iid, "in", use, "Pengembalian transaksi batal", trx_id, when + timedelta(minutes=5)))
                            net_use[iid] -= use
                trx_count += 1

        # Pembelian stok berkala dan koreksi stok opname
        for name, iid in stock_ids.items():
            for _ in range(rng.randint(1, 3)):
                when = now - timedelta(days=rng.randint(1, days), hours=rng.randint(0, 6))
                qty = float(rng.choice([5, 10, 20, 50, 100, 200, 500])) if STOCK_UNIT[name] in ("lembar", "pcs") else float(rng.choice([1, 2, 3, 5]))
                movements.append((iid, "in", qty, "Pembelian stok", None, when))
                net_use[iid] -= qty
            if rng.random() < 0.3:
                when = now - timedelta(days=rng.randint(1, days))
                delta = float(rng.choice([-5, -2, -1, 1, 2]))
                movements.append((iid, "adjust", delta, rng.choice(ADJUST_NOTES), None, when))
                net_use[iid] -= delta

        # Stok awal agar stok akhir = target di STOCK (selalu >= 0)
        for name, unit, target, min_qty in STOCK:
            iid = stock_ids[name]
            opening = max(0.0, round(target + net_use[iid], 6))
            final = round(opening - net_use[iid], 6)
            movements.append((iid, "in", opening, "Stok awal", None, now - timedelta(days=days + 1)))
            conn.execute("UPDATE stock_items SET qty=? WHERE id=?", (final, iid))

        for iid, kind, qty, note, trx_id, when in movements:
            stamp = iso(when)
            conn.execute(
                "INSERT INTO stock_movements(id,stock_item_id,type,qty,note,transaction_id,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?)",
                (new_id(), iid, kind, qty, note, trx_id, stamp, stamp),
            )

        conn.execute("COMMIT")
        print(f"Selesai: {len(SERVICES)} layanan, {len(STOCK)} barang stok, {trx_count} transaksi, "
              f"{item_count} baris item, {len(movements)} pergerakan stok.")
    except BaseException:
        conn.execute("ROLLBACK")
        raise
    finally:
        conn.close()


STOCK_UNIT = {name: unit for name, unit, _, _ in STOCK}


def remove(db_path: Path) -> None:
    conn = sqlite3.connect(db_path, timeout=30)
    conn.isolation_level = None
    conn.execute("BEGIN IMMEDIATE")
    try:
        for table in (
            "stock_movements", "transaction_items", "transactions", "service_stock_usage",
            "service_price_tiers", "services", "stock_items",
        ):
            n = conn.execute(f"DELETE FROM {table} WHERE id LIKE 'dummy-%'").rowcount
            print(f"  {table}: {n} baris dihapus")
        conn.execute("COMMIT")
    except BaseException:
        conn.execute("ROLLBACK")
        raise
    finally:
        conn.close()


def backup(db_path: Path) -> Path:
    dest = db_path.with_name(db_path.name + ".sebelum-dummy")
    src = sqlite3.connect(db_path, timeout=30)
    dst = sqlite3.connect(dest)
    with dst:
        src.backup(dst)
    src.close()
    dst.close()
    return dest


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--db", type=Path, default=DEFAULT_DB)
    ap.add_argument("--hapus", action="store_true", help="hapus data dummy")
    ap.add_argument("--hari", type=int, default=60, help="rentang hari ke belakang (default 60)")
    ap.add_argument("--maks-per-hari", type=int, default=14, help="maksimum transaksi per hari kerja (default 14)")
    ap.add_argument("--seed", type=int, default=20261209, help="seed acak agar hasil bisa diulang")
    args = ap.parse_args()
    if not args.db.exists():
        sys.exit(f"DB tidak ditemukan: {args.db}")
    if args.hapus:
        remove(args.db)
        return
    dest = backup(args.db)
    print(f"Cadangan DB sebelum seeding: {dest}")
    seed(args.db, args.hari, args.maks_per_hari, random.Random(args.seed))


if __name__ == "__main__":
    main()
