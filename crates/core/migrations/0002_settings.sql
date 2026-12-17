CREATE TABLE settings (id TEXT PRIMARY KEY CHECK(id='main'), store_name TEXT NOT NULL, store_address TEXT NOT NULL DEFAULT '', store_phone TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT);
INSERT INTO settings(id,store_name,store_address,store_phone,created_at,updated_at) VALUES('main','Toko Fotocopy','','',datetime('now'),datetime('now'));
