# API fotocopy-core

Semua nama di bawah relatif terhadap `fotocopy_core`. Tanda tangan menunjukkan input dan output secara lengkap, termasuk tipe error `Result`. Operasi database bersifat sinkron. Nilai uang menggunakan bilangan bulat; tanggal menggunakan string sesuai tanda tangan.

## Tipe dan kontrak tingkat crate

- `CoreError`: enum `Database(rusqlite::Error)` atau `Io(std::io::Error)`.
- `Host`: `data_dir(&self) -> Result<PathBuf, CoreError>`, `open_url(&self, url: &str) -> Result<(), CoreError>`, `pick_save_path(&self, suggested_name: &str) -> Result<Option<PathBuf>, CoreError>`. Error ditentukan implementasi host; `None` berarti dialog dibatalkan. Google menerima callback `open_url` secara langsung.

## `db`

Kesalahan SQLite/migrasi memakai `db::Error`; validasi tanggal memakai `String`. Fungsi tanpa `Result` tidak mengembalikan error.

### Tipe publik

```rust
pub struct Error(pub String);
```

### Fungsi publik

- `pub fn latest_migration_version() -> &'static str`  
  Tidak ada error yang dikembalikan.
- `pub fn now() -> String`  
  Tidak ada error yang dikembalikan.
- `pub fn local_date() -> String`  
  Tidak ada error yang dikembalikan.
- `pub fn local_date_at(value: chrono::DateTime<Utc>, offset: chrono::FixedOffset) -> String`  
  Tidak ada error yang dikembalikan.
- `pub fn local_date_for(value: chrono::DateTime<Utc>) -> String`  
  Tidak ada error yang dikembalikan.
- `pub fn local_day_bounds(date: &str) -> Result<(String, String), String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn local_day_bounds_at( date: &str, offset: chrono::FixedOffset, ) -> Result<(String, String), String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn id() -> String`  
  Tidak ada error yang dikembalikan.
- `pub fn initialize(c: &Connection) -> Result<(), Error>`  
  Error: `db::Error`.
- `pub fn seed(c: &Connection) -> Result<(), Error>`  
  Error: `db::Error`.

## `services`

`String`: kesalahan SQLite atau layanan tidak ditemukan.

### Tipe publik

```rust
pub struct PriceTier {
    #[serde(default)]
    pub id: String,
    pub min_qty: i64,
    pub price: i64,
}

pub struct StockUsage {
    #[serde(default)]
    pub id: String,
    pub stock_item_id: String,
    pub qty_per_unit: f64,
}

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
```

### Fungsi publik

- `pub fn services_list_db( c: &rusqlite::Connection, include_inactive: bool, ) -> Result<Vec<Service>, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn service_save_db(c: &rusqlite::Connection, input: ServiceInput) -> Result<Service, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn service_delete_db(c: &rusqlite::Connection, id: String) -> Result<(), String>`  
  Error: `String` (lihat kontrak modul di atas).

## `stock`

`String`: kesalahan SQLite, stok tidak ditemukan/tidak cukup, jumlah atau jenis pergerakan tidak valid.

### Tipe publik

```rust
pub struct StockItem {
    pub id: String,
    pub name: String,
    pub unit: String,
    pub qty: f64,
    pub min_qty: f64,
    pub is_low: bool,
    pub unit_cost: Option<f64>,
    pub cost_missing: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub struct StockItemInput {
    pub id: Option<String>,
    pub name: String,
    pub unit: String,
    pub qty: f64,
    pub min_qty: f64,
    pub total_cost: Option<i64>,
    pub batch_costs: Vec<BatchCostInput>,
}

pub struct StockMovement {
    pub id: String,
    pub stock_item_id: String,
    pub r#type: String,
    pub qty: f64,
    pub note: Option<String>,
    pub transaction_id: Option<String>,
    pub created_at: String,
}

pub struct MoveInput {
    pub stock_item_id: String,
    pub r#type: String,
    pub qty: f64,
    pub note: Option<String>,
    pub total_cost: Option<i64>,
}
```

`total_cost` pada `StockItemInput` hanya dipakai untuk stok awal barang baru; `batch_costs` untuk mengisi modal kelompok yang sudah ada. `unit_cost` adalah modal barang yang akan terjual berikutnya, dan `cost_missing` menandai ada kelompok yang modalnya belum diisi.

### Fungsi publik

- `pub fn get(c: &rusqlite::Connection, id: &str) -> Result<StockItem, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn stock_list_db(c: &rusqlite::Connection) -> Result<Vec<StockItem>, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn stock_save_db(c: &rusqlite::Connection, input: StockItemInput) -> Result<StockItem, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn stock_delete_db(id: String, c: &rusqlite::Connection) -> Result<(), String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn stock_move_db(input: MoveInput, c: &rusqlite::Connection) -> Result<StockItem, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn stock_movements_list_db( stock_item_id: Option<String>, limit: Option<i64>, c: &rusqlite::Connection, ) -> Result<Vec<StockMovement>, String>`  
  Error: `String` (lihat kontrak modul di atas).

## `modal`

Setiap barang masuk menjadi satu kelompok (`stock_batches`) dengan harga belinya sendiri. Penjualan mengambil dari kelompok tertua, dan pemakaiannya dicatat di `stock_batch_usages`. Pembatalan transaksi mengembalikan barang ke kelompok asalnya. Modal barang terjual dihitung saat laporan dibaca, sehingga modal yang diisi belakangan ikut melengkapi laba penjualan lama.

### Tipe publik

```rust
pub struct StockBatch {
    pub id: String,
    pub received_at: String,
    pub qty_in: f64,
    pub qty_left: f64,
    pub unit_cost: Option<f64>,
}

pub struct BatchCostInput {
    pub id: String,
    pub unit_cost: f64,
}

pub struct SalesCost {
    pub cost: i64,
    pub incomplete: i64,
}
```

### Fungsi publik

- `pub fn stock_batches_db(c: &Connection, item: &str) -> Result<Vec<StockBatch>, String>`  
  Kelompok yang masih bersisa, ditambah yang sudah habis tetapi modalnya belum diisi. Error: `String` (lihat kontrak modul di atas).

## `transactions`

`String`: kesalahan SQLite, transaksi atau data masukan tidak valid, pembayaran kurang, stok tidak cukup, atau transaksi sudah dibatalkan.

### Tipe publik

```rust
pub struct InputItem {
    pub service_id: String,
    pub qty: i64,
}

pub struct CreateInput {
    pub customer_name: Option<String>,
    pub note: Option<String>,
    pub payment_method: String,
    pub paid: i64,
    pub items: Vec<InputItem>,
    #[serde(default)]
    pub transfers: Vec<TransferInput>,
}

pub struct TransferInput { pub kind: String, pub amount: i64, pub fee: i64, pub note: Option<String> }
pub struct TransferEntry { pub id: String, pub transaction_id: String, pub kind: String, pub amount: i64, pub fee: i64, pub note: Option<String> }

pub struct Filter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
}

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
    pub transfers: Option<Vec<TransferEntry>>,
}
```

### Fungsi publik

- `pub fn get(c: &rusqlite::Connection, id: &str, with_items: bool) -> Result<Transaction, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn transaction_create_db( c: &mut rusqlite::Connection, input: CreateInput, ) -> Result<Transaction, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn transactions_list_db( c: &rusqlite::Connection, filter: Filter, ) -> Result<Vec<Transaction>, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn transaction_void_db( c: &mut rusqlite::Connection, id: String, reason: Option<String>, ) -> Result<Transaction, String>`  
  Error: `String` (lihat kontrak modul di atas).

Jenis transfer: `transfer_bank`, `tarik_tunai`, `topup_ewallet`, `bayar_tagihan`, `lainnya`. Nominal wajib positif, admin tidak negatif, dan catatan dipangkas maksimal 200 karakter. Transaksi harus berisi layanan atau transfer. Total mencakup subtotal layanan serta nominal dan admin transfer; `pass_through` adalah jumlah nominal transfer. Pembayaran minimal sebesar total dan kembalian adalah selisihnya. Detail transfer dimuat bersama item saat `with_items` aktif.

## `reports`

`String`: kesalahan SQLite atau rentang/tanggal tidak valid.

Pendapatan dan total per hari adalah `total - pass_through`; nominal transfer bukan pendapatan. Total per metode pembayaran tetap total uang transaksi termasuk nominal transfer. Ringkasan transfer menghitung entri, volume nominal, dan biaya admin hanya dari transaksi selesai. `cost` adalah modal bahan stok yang terpakai transaksi selesai; `cost_incomplete` jumlah transaksi yang sebagian bahannya belum punya harga modal. Rincian layanan mencakup baris `transfer:<kind>` sebesar biaya admin.

### Tipe publik

```rust
pub struct Payment {
    pub method: String,
    pub count: i64,
    pub total: i64,
}

pub struct ServiceTotal {
    pub service_id: String,
    pub name: String,
    pub qty: i64,
    pub total: i64,
}

pub struct DailyReport {
    pub date: String,
    pub transaction_count: i64,
    pub revenue: i64,
    pub cost: i64,
    pub cost_incomplete: i64,
    pub transfer_count: i64,
    pub transfer_volume: i64,
    pub transfer_fee_total: i64,
    pub by_payment_method: Vec<Payment>,
    pub by_service: Vec<ServiceTotal>,
    pub low_stock: Vec<StockItem>,
}

pub struct DayTotal {
    pub date: String,
    pub count: i64,
    pub total: i64,
    pub cost: i64,
}

pub struct RangeReport {
    pub date_from: String,
    pub date_to: String,
    pub transaction_count: i64,
    pub revenue: i64,
    pub cost: i64,
    pub cost_incomplete: i64,
    pub transfer_count: i64,
    pub transfer_volume: i64,
    pub transfer_fee_total: i64,
    pub by_day: Vec<DayTotal>,
    pub by_payment_method: Vec<Payment>,
    pub by_service: Vec<ServiceTotal>,
}
```

### Fungsi publik

- `pub fn report_range_db( c: &rusqlite::Connection, date_from: &str, date_to: &str, ) -> Result<RangeReport, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn report_daily_db(c: &rusqlite::Connection, date: &str) -> Result<DailyReport, String>`  
  Error: `String` (lihat kontrak modul di atas).

## `settings`

`String`: kesalahan SQLite atau nama toko kosong.

### Tipe publik

```rust
pub struct Settings {
    pub store_name: String,
    pub store_address: String,
    pub store_phone: String,
}

pub type SettingsInput = Settings;
```

### Fungsi publik

- `pub fn settings_get_db(c: &Connection) -> Result<Settings, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn settings_save_db(c: &Connection, input: SettingsInput) -> Result<Settings, String>`  
  Error: `String` (lihat kontrak modul di atas).

## `backup`

`String`: file/SQLite tidak dapat diakses, backup tidak valid atau terlalu baru, mutex sibuk, atau operasi backup sudah berjalan. `auto_backup_due` tidak mengembalikan error dan menganggap backup jatuh tempo bila pembacaan gagal.

**Blocking:** semua operasi file, penyalinan SQLite, validasi dan restore dapat memblokir; jalankan di thread latar. `install_import_at_locked` hanya boleh dipanggil ketika pemanggil memegang `lock_backup()`. Jangan memegang mutex koneksi saat mengambil lock backup; urutan lock adalah backup kemudian koneksi.

### Tipe publik

```rust
pub struct BackupInfo {
    pub path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

pub struct BackupFile {
    pub name: String,
    pub size_bytes: u64,
    pub created_at: String,
}
```

### Fungsi publik

- `pub fn lock_backup() -> Result<MutexGuard<'static, ()>, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn info(path: &Path) -> Result<BackupInfo, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn copy_db(src: &Connection, dst: &Path) -> Result<(), String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn validate_name(name: &str) -> Result<(), String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn validate_backup(path: &Path) -> Result<(), String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn install_import_at( state: &Mutex<Connection>, source: &Path, target: &Path, backup_dir: &Path, ) -> Result<BackupInfo, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn install_import_at_locked( state: &Mutex<Connection>, source: &Path, target: &Path, backup_dir: &Path, ) -> Result<BackupInfo, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn create_auto(data_dir: &Path, state: &Mutex<Connection>) -> Result<BackupFile, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn backups_dir(data_dir: &Path) -> Result<PathBuf, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn backup_auto_list(data_dir: &Path) -> Result<Vec<BackupFile>, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn export(state: &Mutex<Connection>, path: &Path) -> Result<BackupInfo, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn auto_backup_due(data_dir: &Path) -> bool`  
  Tidak ada error yang dikembalikan.

## `google`

`String`: konfigurasi/kredensial tidak tersedia, proses masuk sibuk, callback/HTTP/Drive gagal, file tidak valid atau terlalu besar, kegagalan file/SQLite, atau mutex sibuk. `google_sign_in` juga meneruskan error callback `open_url`.

**Blocking:** seluruh fungsi publik Google menggunakan filesystem, keyring, OAuth atau HTTP blocking. Jalankan di thread latar; masuk dapat menunggu callback hingga 180 detik. Upload dan restore juga memproses file dan database.

### Tipe publik

```rust
pub struct GoogleStatus {
    pub configured: bool,
    pub signed_in: bool,
    pub email: Option<String>,
    pub auto_backup: bool,
    pub last_cloud_backup_at: Option<String>,
    pub last_cloud_error: Option<String>,
}

pub struct CloudBackup {
    pub id: String,
    pub name: String,
    pub size_bytes: u64,
    pub created_at: String,
}
```

### Fungsi publik

- `pub fn google_status(dir: &Path) -> Result<GoogleStatus, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn google_sign_in<F>(dir: &Path, open_url: F) -> Result<GoogleStatus, String> where F: FnOnce(&str) -> Result<(), String>,`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn google_sign_out(dir: &Path) -> Result<GoogleStatus, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn google_set_auto_backup(dir: &Path, enabled: bool) -> Result<GoogleStatus, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn cloud_backup_now( dir: &Path, state: &Mutex<rusqlite::Connection>, ) -> Result<CloudBackup, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn cloud_backup_list(dir: &Path) -> Result<Vec<CloudBackup>, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn cloud_backup_delete(dir: &Path, id: &str) -> Result<(), String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn cloud_backup_restore( dir: &Path, state: &Mutex<rusqlite::Connection>, id: &str, ) -> Result<backup::BackupInfo, String>`  
  Error: `String` (lihat kontrak modul di atas).
- `pub fn auto_backup_if_due(dir: &Path, state: &Mutex<rusqlite::Connection>) -> Result<(), String>`  
  Error: `String` (lihat kontrak modul di atas).
