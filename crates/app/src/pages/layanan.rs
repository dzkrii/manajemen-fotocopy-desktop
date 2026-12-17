//! Halaman Katalog Layanan dan tarif grosir.

use rune::{Cx, El, KeyEvent, Tx, col};
use rune_kit::{Card, Kit};

use crate::AppState;
use crate::format::format_rupiah_i64;
use crate::pages::{info_row, page_header, placeholder_callout};
use crate::theme::ThemeTokens;

/// Sub-state khusus halaman Layanan.
#[derive(Debug, Default)]
pub struct LayananState {}

/// Menangani event keyboard di halaman Layanan.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Merender halaman Layanan.
pub fn view(
    _s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    _overlays: &mut Vec<El>,
) -> El {
    col()
        .key("page-layanan")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Layanan",
            "Atur katalog layanan, kategori, harga satuan, serta harga grosir bertingkat.",
            t,
        ))
        .child(
            Card::new()
                .title("Daftar Layanan & Tarif", None)
                .child(
                    col()
                        .w_full()
                        .gap(12.0)
                        .child(info_row(
                            "Contoh tarif bertingkat (≥ 50 lembar)",
                            &format!("{} / lembar", format_rupiah_i64(250)),
                            t,
                        ))
                        .child(placeholder_callout(
                            t,
                            k,
                            "CRUD layanan, tier harga grosir, dan pemakaian stok per unit akan dihubungkan ke fotocopy-core.",
                        )),
                )
                .build(k),
        )
}

/// Dipanggil saat halaman dibuka (muat data awal lewat `app_ctx::run_job`).
pub fn on_enter(_s: &mut AppState) {}
