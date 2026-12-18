CREATE TABLE transfer_entries (id TEXT PRIMARY KEY, transaction_id TEXT NOT NULL REFERENCES transactions(id), kind TEXT NOT NULL, amount INTEGER NOT NULL, fee INTEGER NOT NULL, note TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT);
CREATE INDEX idx_transfer_entries_transaction_id ON transfer_entries(transaction_id);
ALTER TABLE transactions ADD COLUMN pass_through INTEGER NOT NULL DEFAULT 0;
