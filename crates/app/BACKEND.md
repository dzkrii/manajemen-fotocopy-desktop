# Backend Rune

`Backend::open` menerima folder data; `open_default` memakai lokasi desktop lama. `startup` menjalankan cadangan yang jatuh tempo dan harus dijalankan melalui `run_background`. Gunakan helper yang sama untuk seluruh operasi cadangan dan Google karena memblokir thread.

API sinkron: `services_list`, `service_save`, `service_delete`, `stock_list`, `stock_save`, `stock_delete`, `stock_move`, `stock_movements_list`, `transaction_create`, `transaction_get`, `transactions_list`, `transaction_void`, `report_daily`, `report_range`, `settings_get`, `settings_save`.

API blocking: `backup_export`, `backup_import`, `backup_list`, `backup_create`, `google_status`, `google_sign_in`, `google_sign_out`, `google_set_auto_backup`, `cloud_backup_now`, `cloud_backup_list`, `cloud_backup_delete`, `cloud_backup_restore`, `startup`.

`DesktopHost` menggunakan rfd karena menyediakan dialog simpan sinkron lintas platform yang sesuai kontrak `Host`; panggil dari thread latar agar UI tidak tertahan.
