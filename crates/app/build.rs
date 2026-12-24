#![forbid(unsafe_code)]

fn main() {
    println!("cargo:rerun-if-changed=app-icon.rc");
    println!("cargo:rerun-if-changed=../../src-tauri/icons/icon.ico");
    embed_resource::compile_for("app-icon.rc", ["fotocopy-app"], embed_resource::NONE)
        .manifest_required()
        .expect("Gagal menyematkan ikon aplikasi Windows");
}
