//! Halaman Manajemen Stok dan pergerakan bahan habis pakai.

use rune::{Cx, El, KeyEvent, Tx, col, row, text};
use rune_kit::Kit;

use crate::AppState;
use crate::format::format_qty;
use crate::pages::{body_style, page_header, placeholder_callout, section_card, summary_tile};
use crate::theme::ThemeTokens;

/// Sub-state khusus halaman Stok.
#[derive(Debug, Default)]
pub struct StokState {}

/// Menangani event keyboard di halaman Stok.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Merender halaman Stok.
pub fn view(
    _s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    _overlays: &mut Vec<El>,
) -> El {
    col()
        .key("page-stok")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Stok",
            "Pantau persediaan kertas, tinta/toner, plastik laminating, dan bahan habis pakai.",
            t,
        ))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(summary_tile(
                    "Contoh satuan desimal",
                    &format!("{} liter", format_qty(Some(2.5), 3)),
                    "Mendukung pecahan toner/tinta",
                    t,
                ))
                .child(summary_tile(
                    "Stok menipis",
                    "0 item",
                    "Ambang minimum per bahan",
                    t,
                )),
        )
        .child(
            section_card(t, k)
                .child(
                    text("Riwayat Pergerakan Stok")
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(placeholder_callout(
                    t,
                    k,
                    "Tabel stok barang dan mutasi masuk/keluar/koreksi akan dihubungkan ke fotocopy-core.",
                )),
        )
}

/// Dipanggil saat halaman dibuka (muat data awal lewat `app_ctx::run_job`).
pub fn on_enter(_s: &mut AppState) {}
