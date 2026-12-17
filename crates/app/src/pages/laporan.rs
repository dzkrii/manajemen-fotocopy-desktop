//! Halaman Laporan pendapatan dan visualisasi metrik toko.

use rune::{Cx, El, KeyEvent, Tx, col, row, text};
use rune_kit::Kit;

use crate::AppState;
use crate::format::{format_date_long, format_rupiah};
use crate::pages::{body_style, page_header, placeholder_callout, section_card, summary_tile};
use crate::theme::ThemeTokens;

/// Sub-state khusus halaman Laporan.
#[derive(Debug, Default)]
pub struct LaporanState {}

/// Menangani event keyboard di halaman Laporan.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Merender halaman Laporan.
pub fn view(
    _s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    _overlays: &mut Vec<El>,
) -> El {
    col()
        .key("page-laporan")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Laporan",
            "Ringkasan pendapatan harian, rentang tanggal, komposisi pembayaran, dan layanan terlaris.",
            t,
        ))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(summary_tile(
                    "Pendapatan hari ini",
                    &format_rupiah(Some(0.0)),
                    &format_date_long("2026-12-17"),
                    t,
                ))
                .child(summary_tile(
                    "Rata-rata nota",
                    &format_rupiah(Some(0.0)),
                    "Tunai, Transfer, QRIS",
                    t,
                ))
                .child(summary_tile(
                    "Transaksi batal",
                    "0 nota",
                    "Tingkat pembatalan 0%",
                    t,
                )),
        )
        .child(
            section_card(t, k)
                .child(
                    text("Visualisasi Laporan")
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(placeholder_callout(
                    t,
                    k,
                    "Grafik tren (LineChart), daftar batang (BarChart), serta DonutChart/Heatmap kustom akan diisi dari data fotocopy-core.",
                )),
        )
}

/// Dipanggil saat halaman dibuka (muat data awal lewat `app_ctx::run_job`).
pub fn on_enter(_s: &mut AppState) {}
