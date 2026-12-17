//! Komponen grafik murni (`DonutChart` dan `Heatmap`) berbasis Rune untuk layar Laporan.
//!
//! Seluruh komponen bersifat murni: menerima data, state interaksi, dan token tema
//! [`ThemeTokens`](crate::theme::ThemeTokens) lewat parameter tanpa memanggil backend.
//!
//! # Contoh penggunaan singkat
//!
//! ```no_run
//! use fotocopy_app::charts::{
//!     DonutChart, DonutRow, DonutState, Heatmap, HeatmapState, donut, heatmap,
//! };
//! use fotocopy_app::format::format_rupiah;
//! use fotocopy_app::theme::{ThemeId, theme_tokens};
//! use rune::{Cx, El, col};
//!
//! #[derive(Default)]
//! struct LaporanState {
//!     donut_state: DonutState,
//!     heatmap_state: HeatmapState,
//! }
//!
//! fn view(s: &LaporanState, _cx: &mut Cx<LaporanState>) -> El {
//!     let tokens = theme_tokens(ThemeId::Terang);
//!     let rows = vec![
//!         DonutRow::new("Tunai", 1_450_000.0),
//!         DonutRow::new("QRIS", 820_000.0),
//!         DonutRow::new("Transfer", 430_000.0),
//!     ];
//!     let mut matrix = [[0.0_f64; 24]; 7];
//!     matrix[0][9] = 14.0;
//!
//!     col()
//!         .gap(20.0)
//!         .child(
//!             DonutChart::new("metode-bayar", &rows, s.donut_state, &tokens)
//!                 .label("Komposisi metode pembayaran")
//!                 .format_value(|v| format_rupiah(Some(v)))
//!                 .on_state(|app: &mut LaporanState| &mut app.donut_state)
//!                 .build(),
//!         )
//!         .child(heatmap("jam-sibuk", &matrix, s.heatmap_state, &tokens))
//! }
//! ```

pub mod donut;
pub mod heatmap;
pub mod legend;

use rune::Color;

use crate::format::format_qty;

pub use donut::{
    DEFAULT_DONUT_MAX_SLICES, DEFAULT_DONUT_SIZE, DonutChart, DonutRow, DonutSlice, DonutState,
    build_donut_shape, compute_donut_slices, donut, hit_test_donut_slice, prepare_donut_rows,
};
pub use heatmap::{
    HEATMAP_DAYS, HEATMAP_HOURS, Heatmap, HeatmapCell, HeatmapState, WEEKDAY_LONG, WEEKDAY_SHORT,
    heatmap, heatmap_cell_color, heatmap_level, heatmap_max, heatmap_total,
    normalize_heatmap_matrix,
};
pub use legend::{build_donut_legend, build_heat_scale_legend};

/// Meredupkan warna dengan mengalikan kanal alfa terhadap `factor` (`0.0..=1.0`).
#[inline]
pub(crate) fn dim_color(color: Color, factor: f32) -> Color {
    let clamped = if factor.is_finite() {
        factor.clamp(0.0, 1.0)
    } else {
        1.0
    };
    color.alpha(color.a * clamped)
}

/// Memformat nilai persentase gaya Indonesia dengan pemisah desimal koma (mis. `"42,5%"`).
#[inline]
pub fn format_percent_id(pct: f64) -> String {
    if !pct.is_finite() {
        return "0%".to_string();
    }
    format!("{}%", format_qty(Some(pct), 1))
}
