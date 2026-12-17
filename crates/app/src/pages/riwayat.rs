//! Halaman Riwayat transaksi.

use rune::{Cx, El, KeyEvent, Tx, col, row, text};
use rune_kit::Kit;

use crate::AppState;
use crate::format::{format_date_long, format_rupiah};
use crate::pages::{body_style, page_header, placeholder_callout, section_card, summary_tile};
use crate::theme::ThemeTokens;

/// Sub-state khusus halaman Riwayat.
#[derive(Debug, Default)]
pub struct RiwayatState {}

/// Menangani event keyboard di halaman Riwayat.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Merender halaman Riwayat.
pub fn view(
    _s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    _overlays: &mut Vec<El>,
) -> El {
    col()
        .key("page-riwayat")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Riwayat",
            "Telusuri daftar transaksi selesai dan dibatalkan beserta detail pembayarannya.",
            t,
        ))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(summary_tile(
                    "Tanggal contoh",
                    &format_date_long("2026-12-17"),
                    "Filter rentang tanggal",
                    t,
                ))
                .child(summary_tile(
                    "Total transaksi",
                    "0 transaksi",
                    "Menunggu data lokal",
                    t,
                ))
                .child(summary_tile(
                    "Omzet periode",
                    &format_rupiah(Some(0.0)),
                    "Hanya transaksi selesai",
                    t,
                )),
        )
        .child(
            section_card(t, k)
                .child(
                    text("Daftar Transaksi")
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(placeholder_callout(
                    t,
                    k,
                    "Tabel transaksi dengan pagination, pencarian nota, dan dialog pembatalan akan dihubungkan ke fotocopy-core.",
                )),
        )
}

/// Dipanggil saat halaman dibuka (muat data awal lewat `app_ctx::run_job`).
pub fn on_enter(_s: &mut AppState) {}
