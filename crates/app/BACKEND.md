# Backend Rune

`Backend::open` menerima folder data; `open_default` memakai lokasi desktop lama. `Backend::startup()` harus dipanggil UI saat aplikasi dimulai untuk menjalankan cadangan yang jatuh tempo. Seluruh metode backup, Google, cloud, dan startup bersifat blocking dan WAJIB dijalankan melalui `run_background`.

API sinkron: `services_list`, `service_save`, `service_delete`, `stock_list`, `stock_save`, `stock_delete`, `stock_move`, `stock_movements_list`, `transaction_create`, `transaction_get`, `transactions_list`, `transaction_void`, `report_daily`, `report_range`, `settings_get`, `settings_save`.

API blocking: `backup_export`, `backup_import`, `backup_list`, `backup_create`, `google_status`, `google_sign_in`, `google_sign_out`, `google_set_auto_backup`, `cloud_backup_now`, `cloud_backup_list`, `cloud_backup_delete`, `cloud_backup_restore`, `startup`.

`DesktopHost` menggunakan rfd karena menyediakan dialog simpan sinkron lintas platform yang sesuai kontrak `Host`; panggil dari thread latar agar UI tidak tertahan.

`UiError` menyediakan `message` siap tampil dalam Bahasa Indonesia dan `retryable` untuk menunjukkan apakah operasi dapat dicoba ulang. `detail` menyimpan pesan asli untuk log atau debugging; pesan core yang tidak cocok dengan pola yang dikenali diteruskan apa adanya.

Transaksi dapat memuat `transfers` bersama layanan. `total` mencakup nominal transfer dan admin; `pass_through` hanya nominal transfer. Pendapatan laporan adalah `total - pass_through`, sedangkan total per metode pembayaran mencakup nominal transfer. `KasirCart` menyediakan `transfers_total`, `pass_through`, dan `grand_total` untuk integrasi kasir.
