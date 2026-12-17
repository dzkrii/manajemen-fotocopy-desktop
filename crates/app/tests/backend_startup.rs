//! `Backend::startup()` dijalankan di proses test sendiri karena `BACKUP_LOCK` di core bersifat
//! global per proses dan tidak boleh berebut dengan test cadangan lain.

use fotocopy_app::backend::Backend;

#[test]
fn startup_membuat_cadangan_harian_hanya_sekali() {
    let dir = tempfile::tempdir().unwrap();
    let backend = Backend::open(dir.path()).unwrap();
    assert!(backend.backup_list().unwrap().is_empty());

    backend.startup().unwrap();
    assert_eq!(backend.backup_list().unwrap().len(), 1);

    // Pemanggilan kedua di hari yang sama tidak membuat cadangan baru.
    backend.startup().unwrap();
    assert_eq!(backend.backup_list().unwrap().len(), 1);
}
