#![forbid(unsafe_code)]
// Tanpa ini Windows membuka jendela Command Prompt di belakang aplikasi.
// Build debug tetap memakai konsol supaya log terlihat.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    fotocopy_app::run();
}
