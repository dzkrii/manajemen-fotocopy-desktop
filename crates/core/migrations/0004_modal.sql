-- Setiap barang masuk adalah satu kelompok dengan harga belinya sendiri. Penjualan mengambil dari kelompok tertua.
CREATE TABLE stock_batches (id TEXT PRIMARY KEY, stock_item_id TEXT NOT NULL REFERENCES stock_items(id), qty_in REAL NOT NULL, qty_left REAL NOT NULL, total_cost INTEGER, received_at TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT);
CREATE INDEX idx_stock_batches_item ON stock_batches(stock_item_id, received_at);
CREATE TABLE stock_batch_usages (id TEXT PRIMARY KEY, batch_id TEXT NOT NULL REFERENCES stock_batches(id), transaction_id TEXT REFERENCES transactions(id), qty REAL NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT);
CREATE INDEX idx_stock_batch_usages_batch ON stock_batch_usages(batch_id);
CREATE INDEX idx_stock_batch_usages_transaction ON stock_batch_usages(transaction_id);
-- Stok yang sudah ada menjadi satu kelompok yang modalnya belum diisi (total_cost NULL).
INSERT INTO stock_batches(id,stock_item_id,qty_in,qty_left,total_cost,received_at,created_at,updated_at) SELECT lower(hex(randomblob(16))),id,qty,qty,NULL,created_at,updated_at,updated_at FROM stock_items WHERE qty>0 AND deleted_at IS NULL;
