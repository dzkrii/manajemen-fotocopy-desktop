#![forbid(unsafe_code)]
// Tanpa ini Windows membuka jendela Command Prompt di belakang aplikasi.
// Build debug tetap memakai konsol supaya log terlihat.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "windows")]
    rune::set_app_icon_resource(1);

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if let Err(error) =
        rune::set_app_icon(include_bytes!("../../../src-tauri/icons/128x128@2x.png").as_slice())
    {
        eprintln!("Ikon aplikasi tidak dapat dimuat: {error}");
    }

    fotocopy_app::run();
}
