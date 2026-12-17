//! Komponen grafik heatmap hari × jam ([`Heatmap`] / [`heatmap`]).
//!
//! Menampilkan matriks intensitas 7 hari (`Senin`–`Minggu`) × 24 jam (`00`–`23`)
//! menggunakan skala warna sekuensial 5 tingkat dari token tema, readout nilai
//! langsung saat hover/fokus, tooltip native (`El::help`), legenda skala, serta
//! keadaan kosong yang rapi.

use std::rc::Rc;

use rune::tok::motion;
use rune::{
    Color, Cursor, El, Key, KeyEvent, LiveRegion, Spring, TextStyle, Transition, Tx, col, el,
    row, text,
};

use crate::format::format_qty;
use crate::theme::ThemeTokens;

use super::legend::build_heat_scale_legend;

/// Jumlah hari dalam matriks heatmap (`Senin`..`Minggu`).
pub const HEATMAP_DAYS: usize = 7;
/// Jumlah jam per hari dalam matriks heatmap (`00`..`23`).
pub const HEATMAP_HOURS: usize = 24;
/// Nama hari lengkap Bahasa Indonesia (indeks 0 = Senin).
pub const WEEKDAY_LONG: [&str; HEATMAP_DAYS] = [
    "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
];
/// Singkatan hari 3 huruf Bahasa Indonesia (indeks 0 = Sen).
pub const WEEKDAY_SHORT: [&str; HEATMAP_DAYS] = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];

type CellHook = Rc<dyn Fn(El, usize, usize) -> El>;
type FormatFn = Rc<dyn Fn(f64) -> String>;

/// Representasi satu sel terhitung pada [`Heatmap`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeatmapCell {
    pub day: usize,
    pub hour: usize,
    pub value: f64,
    pub level: usize,
    pub color: Color,
}

/// State interaksi [`Heatmap`] yang dipegang oleh aplikasi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeatmapState {
    pub hovered: Option<(usize, usize)>,
    pub focused: Option<(usize, usize)>,
}

impl HeatmapState {
    /// Mengembalikan koordinat sel `(day, hour)` yang aktif (`hovered` diprioritaskan atas `focused`).
    pub fn active_cell(&self) -> Option<(usize, usize)> {
        self.hovered
            .filter(|&(d, h)| d < HEATMAP_DAYS && h < HEATMAP_HOURS)
            .or_else(|| {
                self.focused
                    .filter(|&(d, h)| d < HEATMAP_DAYS && h < HEATMAP_HOURS)
            })
    }

    /// Menghapus state hover sel.
    pub fn clear_hover(&mut self) {
        self.hovered = None;
    }

    /// Menghapus state fokus keyboard sel.
    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    /// Mereset seluruh state interaksi.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Menormalkan irisan matriks dinamis menjadi matriks tetap `7 × 24` dengan mengganti nilai
/// negatif, non-finite, atau sel yang hilang menjadi `0.0`.
pub fn normalize_heatmap_matrix(rows: &[Vec<f64>]) -> [[f64; HEATMAP_HOURS]; HEATMAP_DAYS] {
    let mut out = [[0.0_f64; HEATMAP_HOURS]; HEATMAP_DAYS];
    for (d, row) in rows.iter().take(HEATMAP_DAYS).enumerate() {
        for (h, &v) in row.iter().take(HEATMAP_HOURS).enumerate() {
            out[d][h] = if v.is_finite() && v > 0.0 { v } else { 0.0 };
        }
    }
    out
}

/// Mengembalikan nilai maksimum valid di dalam matriks `7 × 24` (`0.0` bila semuanya nol/kosong).
pub fn heatmap_max(matrix: &[[f64; HEATMAP_HOURS]; HEATMAP_DAYS]) -> f64 {
    let mut max = 0.0_f64;
    for row in matrix {
        for &v in row {
            if v.is_finite() && v > max {
                max = v;
            }
        }
    }
    max
}

/// Mengembalikan jumlah total seluruh nilai positif valid di dalam matriks `7 × 24`.
pub fn heatmap_total(matrix: &[[f64; HEATMAP_HOURS]; HEATMAP_DAYS]) -> f64 {
    let mut sum = 0.0_f64;
    for row in matrix {
        for &v in row {
            if v.is_finite() && v > 0.0 {
                sum += v;
            }
        }
    }
    sum
}

/// Memetakan nilai sel `value` relatif terhadap `max` ke tingkat warna `0..=4`.
pub fn heatmap_level(value: f64, max: f64) -> usize {
    if !value.is_finite() || value <= 0.0 || !max.is_finite() || max <= 0.0 {
        return 0;
    }
    let ratio = (value / max) * 4.0;
    (ratio.ceil() as isize).clamp(1, 4) as usize
}

/// Mengambil warna sel dari palet 5 tingkat tema berdasarkan `value` dan `max`.
pub fn heatmap_cell_color(value: f64, max: f64, heat_palette: &[Color; 5]) -> Color {
    heat_palette[heatmap_level(value, max)]
}

/// Memformat label sel Bahasa Indonesia, misalnya `"Senin, 09.00: 12 trx"`.
pub fn format_heatmap_cell_label(day: usize, hour: usize, formatted_value: &str) -> String {
    let day_name = WEEKDAY_LONG.get(day).copied().unwrap_or("Hari");
    format!("{day_name}, {:02}.00: {formatted_value}", hour.min(23))
}

/// Menghitung seluruh sel heatmap terstruktur dalam urutan baris-utama `(day, hour)`.
pub fn compute_heatmap_cells(
    matrix: &[[f64; HEATMAP_HOURS]; HEATMAP_DAYS],
    heat_palette: &[Color; 5],
) -> Vec<HeatmapCell> {
    let max = heatmap_max(matrix);
    let mut cells = Vec::with_capacity(HEATMAP_DAYS * HEATMAP_HOURS);
    for (day, row) in matrix.iter().enumerate() {
        for (hour, &raw) in row.iter().enumerate() {
            let value = if raw.is_finite() && raw > 0.0 {
                raw
            } else {
                0.0
            };
            let level = heatmap_level(value, max);
            cells.push(HeatmapCell {
                day,
                hour,
                value,
                level,
                color: heat_palette[level],
            });
        }
    }
    cells
}

/// Pembangun komponen heatmap 7 hari × 24 jam dengan readout nilai dan legenda skala.
pub struct Heatmap<'a> {
    key: String,
    matrix: [[f64; HEATMAP_HOURS]; HEATMAP_DAYS],
    state: HeatmapState,
    tokens: &'a ThemeTokens,
    label: String,
    empty_message: String,
    cell_height: f32,
    format_value: FormatFn,
    reduced_motion: bool,
    cell_hook: Option<CellHook>,
}

impl<'a> Heatmap<'a> {
    /// Membuat builder `Heatmap` baru dari matriks `7 × 24`, state interaksi, dan token tema.
    pub fn new(
        key: impl Into<String>,
        matrix: &[[f64; HEATMAP_HOURS]; HEATMAP_DAYS],
        state: HeatmapState,
        tokens: &'a ThemeTokens,
    ) -> Self {
        Self {
            key: key.into(),
            matrix: *matrix,
            state,
            tokens,
            label: "Transaksi menurut hari dan jam".to_string(),
            empty_message: "Belum ada transaksi selesai pada rentang tanggal ini.".to_string(),
            cell_height: 18.0,
            format_value: Rc::new(|v| format!("{} trx", format_qty(Some(v), 0))),
            reduced_motion: false,
            cell_hook: None,
        }
    }

    /// Menetapkan label aksesibilitas wilayah heatmap.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Menetapkan pesan saat seluruh sel bernilai nol / kosong.
    pub fn empty_message(mut self, message: impl Into<String>) -> Self {
        self.empty_message = message.into();
        self
    }

    /// Menetapkan tinggi sel dalam poin logika (bawaan `18.0`).
    pub fn cell_height(mut self, height: f32) -> Self {
        if height.is_finite() && height >= 8.0 {
            self.cell_height = height;
        }
        self
    }

    /// Menetapkan pemformat nilai sel untuk tooltip dan baris readout.
    pub fn format_value(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format_value = Rc::new(f);
        self
    }

    /// Memaksa mode hemat gerak secara eksplisit (Rune juga menghormati preferensi sistem).
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    /// Menghubungkan state [`HeatmapState`] milik aplikasi untuk hover dan navigasi keyboard.
    pub fn on_state<S: 'static>(
        mut self,
        accessor: impl Fn(&mut S) -> &mut HeatmapState + Clone + 'static,
    ) -> Self {
        let base_key = self.key.clone();
        self.cell_hook = Some(Rc::new(move |cell_el: El, day: usize, hour: usize| {
            let acc_hover = accessor.clone();
            let acc_focus = accessor.clone();
            let acc_key = accessor.clone();
            let kb_key = base_key.clone();

            cell_el
                .on_hover_change(move |app: &mut S, inside, tx| {
                    let st = acc_hover(app);
                    if inside {
                        st.hovered = Some((day, hour));
                        tx.instant();
                    } else if st.hovered == Some((day, hour)) {
                        st.hovered = None;
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                })
                .on_focus_change(move |app: &mut S, focused, tx| {
                    let st = acc_focus(app);
                    if focused && tx.focus_visible() {
                        st.focused = Some((day, hour));
                        tx.instant();
                    } else if !focused && st.focused == Some((day, hour)) {
                        st.focused = None;
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                })
                .on_key(move |app: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    let st = acc_key(app);
                    let target = match &ev.key {
                        Key::Right => Some((day, (hour + 1) % HEATMAP_HOURS)),
                        Key::Left => Some((day, (hour + HEATMAP_HOURS - 1) % HEATMAP_HOURS)),
                        Key::Down => Some(((day + 1) % HEATMAP_DAYS, hour)),
                        Key::Up => Some(((day + HEATMAP_DAYS - 1) % HEATMAP_DAYS, hour)),
                        Key::Home => Some((day, 0)),
                        Key::End => Some((day, HEATMAP_HOURS - 1)),
                        Key::Escape => {
                            st.clear();
                            tx.instant();
                            return true;
                        }
                        _ => None,
                    };
                    if let Some((nd, nh)) = target {
                        st.focused = Some((nd, nh));
                        tx.focus(format!("{kb_key}-cell-{nd}-{nh}"), true);
                        tx.instant();
                        true
                    } else {
                        false
                    }
                })
        }));
        self
    }

    /// Merakit komponen [`Heatmap`] menjadi elemen Rune [`El`].
    pub fn build(self) -> El {
        let enter_transition = if self.reduced_motion {
            Transition::none()
        } else {
            Transition::scale(0.97)
                .combined(Transition::opacity())
                .springs(motion::pair::SETTLE)
        };
        let state_motion = if self.reduced_motion {
            Spring::NONE
        } else {
            motion::SNAP
        };

        let total = heatmap_total(&self.matrix);
        if total <= 0.0 {
            return col()
                .key(format!("{}-empty", self.key))
                .role("region")
                .label(format!("{}: {}", self.label, self.empty_message))
                .w_full()
                .padding(18.0)
                .gap(8.0)
                .radius(8.0)
                .fill(self.tokens.bg_subtle)
                .border(1.0, self.tokens.border)
                .items_center()
                .justify_center()
                .child(
                    text(&self.empty_message)
                        .font(TextStyle::new(13.0, 400.0))
                        .color(self.tokens.text_muted)
                        .wrap(),
                );
        }

        let max = heatmap_max(&self.matrix);
        let active = self.state.active_cell();

        let mut header_row = row()
            .key(format!("{}-hours", self.key))
            .w_full()
            .gap(3.0)
            .items_center()
            .a11y_hidden()
            .child(el().w(36.0));

        for hour in 0..HEATMAP_HOURS {
            let lbl = if hour % 3 == 0 {
                format!("{hour:02}")
            } else {
                String::new()
            };
            header_row = header_row.child(
                row().grow(1.0).min_w(12.0).justify_center().child(
                    text(lbl)
                        .font(TextStyle::new(10.5, 500.0).features("'tnum' 1"))
                        .color(self.tokens.text_muted)
                        .single_line(),
                ),
            );
        }

        let mut grid_box = col()
            .key(format!("{}-grid", self.key))
            .role("grid")
            .label(&self.label)
            .w_full()
            .gap(3.0)
            .child(header_row);

        for day in 0..HEATMAP_DAYS {
            let mut day_row = row()
                .key(format!("{}-row-{day}", self.key))
                .role("row")
                .w_full()
                .gap(3.0)
                .items_center()
                .child(
                    text(WEEKDAY_SHORT[day])
                        .w(36.0)
                        .font(TextStyle::new(11.0, 500.0))
                        .color(self.tokens.text_muted)
                        .single_line(),
                );

            for hour in 0..HEATMAP_HOURS {
                let raw = self.matrix[day][hour];
                let val = if raw.is_finite() && raw > 0.0 {
                    raw
                } else {
                    0.0
                };
                let color = heatmap_cell_color(val, max, &self.tokens.charts.heat);
                let val_str = (self.format_value)(val);
                let cell_label = format_heatmap_cell_label(day, hour, &val_str);
                let is_active = active == Some((day, hour));

                let mut cell = el()
                    .key(format!("{}-cell-{day}-{hour}", self.key))
                    .role("gridcell")
                    .label(cell_label.clone())
                    .help(cell_label)
                    .focusable(true)
                    .focus_ring(2.0, -1.0, self.tokens.focus_ring)
                    .cursor(Cursor::Pointer)
                    .grow(1.0)
                    .min_w(12.0)
                    .h(self.cell_height)
                    .radius(3.0)
                    .fill(color)
                    .border(
                        if is_active { 2.0 } else { 0.5 },
                        if is_active {
                            self.tokens.text_primary
                        } else {
                            self.tokens.border.alpha(0.45)
                        },
                    );

                if let Some(hook) = &self.cell_hook {
                    cell = hook(cell, day, hour);
                }

                day_row = day_row.child(cell);
            }

            grid_box = grid_box.child(day_row);
        }

        let readout = match active {
            Some((day, hour)) => {
                let raw = self.matrix[day][hour];
                let val = if raw.is_finite() && raw > 0.0 {
                    raw
                } else {
                    0.0
                };
                let val_str = (self.format_value)(val);
                let swatch_color = heatmap_cell_color(val, max, &self.tokens.charts.heat);
                let prefix = format!("{}, {:02}.00:", WEEKDAY_LONG[day], hour);

                row()
                    .key(format!("{}-readout", self.key))
                    .role("status")
                    .live_region(LiveRegion::Polite)
                    .w_full()
                    .min_h(22.0)
                    .px(8.0)
                    .py(3.0)
                    .gap(6.0)
                    .items_center()
                    .radius(6.0)
                    .fill(self.tokens.bg_subtle)
                    .border(1.0, self.tokens.border)
                    .child(
                        el()
                            .size(10.0, 10.0)
                            .radius(2.5)
                            .fill(swatch_color)
                            .a11y_hidden(),
                    )
                    .child(
                        text(prefix)
                            .key(format!("{}-readout-label", self.key))
                            .font(TextStyle::new(12.5, 500.0))
                            .color(self.tokens.text_secondary),
                    )
                    .child(
                        text(val_str)
                            .key(format!("{}-readout-value", self.key))
                            .font(TextStyle::new(12.5, 700.0).features("'tnum' 1"))
                            .color(self.tokens.text_primary),
                    )
            }
            None => row()
                .key(format!("{}-readout", self.key))
                .role("status")
                .live_region(LiveRegion::Polite)
                .w_full()
                .min_h(22.0)
                .py(3.0)
                .items_center()
                .child(
                    text("Arahkan penunjuk atau fokus ke kotak untuk melihat nilai.")
                        .key(format!("{}-readout-label", self.key))
                        .font(TextStyle::new(12.5, 400.0))
                        .color(self.tokens.text_muted),
                ),
        };

        let scale = build_heat_scale_legend(&self.key, self.tokens);

        col()
            .key(self.key)
            .role("region")
            .label(self.label)
            .w_full()
            .gap(10.0)
            .motion(state_motion)
            .transition(enter_transition)
            .child(grid_box)
            .child(readout)
            .child(scale)
    }
}

/// Fungsi ringkas untuk membangun [`Heatmap`] interaktif dari matriks 7×24, state, dan token tema.
pub fn heatmap(
    key: impl Into<String>,
    matrix: &[[f64; HEATMAP_HOURS]; HEATMAP_DAYS],
    state: HeatmapState,
    tokens: &ThemeTokens,
) -> El {
    Heatmap::new(key, matrix, state, tokens).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ThemeId, theme_tokens};
    use rune::{Cx, Env, Runtime};

    #[test]
    fn heatmap_level_scales_values_from_zero_to_four() {
        assert_eq!(heatmap_level(0.0, 10.0), 0);
        assert_eq!(heatmap_level(-5.0, 10.0), 0);
        assert_eq!(heatmap_level(f64::NAN, 10.0), 0);
        assert_eq!(heatmap_level(5.0, 0.0), 0);
        assert_eq!(heatmap_level(1.0, 10.0), 1);
        assert_eq!(heatmap_level(2.5, 10.0), 1);
        assert_eq!(heatmap_level(2.6, 10.0), 2);
        assert_eq!(heatmap_level(5.0, 10.0), 2);
        assert_eq!(heatmap_level(7.5, 10.0), 3);
        assert_eq!(heatmap_level(7.6, 10.0), 4);
        assert_eq!(heatmap_level(10.0, 10.0), 4);
        assert_eq!(heatmap_level(25.0, 10.0), 4);
    }

    #[test]
    fn normalize_matrix_and_palette_mapping() {
        let raw = vec![
            vec![0.0, 4.0, -2.0, f64::NAN],
            vec![8.0, 16.0],
        ];
        let norm = normalize_heatmap_matrix(&raw);
        assert_eq!(heatmap_max(&norm), 16.0);
        assert_eq!(heatmap_total(&norm), 28.0);
        assert_eq!(norm[0][2], 0.0);
        assert_eq!(norm[0][3], 0.0);

        let tokens = theme_tokens(ThemeId::Terang);
        let cells = compute_heatmap_cells(&norm, &tokens.charts.heat);
        assert_eq!(cells.len(), HEATMAP_DAYS * HEATMAP_HOURS);
        assert_eq!(cells[0].color, tokens.charts.heat[0]);
        assert_eq!(cells[1].level, 1);
        assert_eq!(cells[1].color, tokens.charts.heat[1]);
        assert_eq!(cells[24].level, 2);
        assert_eq!(cells[25].level, 4);
        assert_eq!(cells[25].color, tokens.charts.heat[4]);
    }

    #[derive(Default)]
    struct HeatmapHarness {
        heat: HeatmapState,
        matrix: [[f64; HEATMAP_HOURS]; HEATMAP_DAYS],
    }

    fn heatmap_view(s: &HeatmapHarness, _: &mut Cx<HeatmapHarness>) -> El {
        let tokens = theme_tokens(ThemeId::Terang);
        col().padding(16.0).child(
            Heatmap::new("busy", &s.matrix, s.heat, &tokens)
                .label("Jam sibuk transaksi")
                .reduced_motion(true)
                .on_state(|st: &mut HeatmapHarness| &mut st.heat)
                .build(),
        )
    }

    fn element_text(rt: &Runtime<HeatmapHarness>, key: &str) -> String {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
            .unwrap_or_default()
    }

    #[test]
    fn headless_heatmap_hover_and_keyboard_focus_update_readout() {
        let mut matrix = [[0.0_f64; HEATMAP_HOURS]; HEATMAP_DAYS];
        matrix[0][9] = 12.0;
        matrix[0][10] = 5.0;
        matrix[1][9] = 3.0;

        let state = HeatmapHarness {
            heat: HeatmapState::default(),
            matrix,
        };
        let mut rt = Runtime::new(state, heatmap_view, (760.0, 320.0), Env::new(false, 1.0))
            .strict_keys(true);
        rt.frame(0.0);

        assert_eq!(
            element_text(&rt, "busy-readout-label"),
            "Arahkan penunjuk atau fokus ke kotak untuk melihat nilai."
        );

        // Hover sel Senin jam 09.00.
        let (cx, cy) = rt.find("busy-cell-0-9").expect("cell 0-9 should exist");
        rt.pointer_move(cx, cy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.heat.hovered, Some((0, 9)));
        assert_eq!(element_text(&rt, "busy-readout-label"), "Senin, 09.00:");
        assert_eq!(element_text(&rt, "busy-readout-value"), "12 trx");

        // Keluar dari grid menghapus readout aktif.
        rt.pointer_move(2.0, 2.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.heat.hovered, None);

        // Fokus sel via Tab lalu panah kanan & panah bawah memindahkan fokus dan readout.
        rt.key(KeyEvent::from(Key::Tab));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.heat.focused, Some((0, 0)));
        assert_eq!(element_text(&rt, "busy-readout-label"), "Senin, 00.00:");
        assert_eq!(element_text(&rt, "busy-readout-value"), "0 trx");

        // Pindah ke (0, 9) secara fokus langsung lalu panah kanan ke (0, 10).
        rt.state.heat.focused = Some((0, 9));
        let mut rt = Runtime::new(
            HeatmapHarness {
                heat: HeatmapState::default(),
                matrix,
            },
            heatmap_view,
            (760.0, 320.0),
            Env::new(false, 1.0),
        )
        .strict_keys(true);
        rt.frame(0.0);
        rt.key(KeyEvent::from(Key::Tab));
        rt.frame(1.0 / 60.0);
        for _ in 0..9 {
            rt.key(KeyEvent::from(Key::Right));
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(rt.state.heat.focused, Some((0, 9)));
        assert_eq!(element_text(&rt, "busy-readout-label"), "Senin, 09.00:");
        assert_eq!(element_text(&rt, "busy-readout-value"), "12 trx");

        rt.key(KeyEvent::from(Key::Right));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.heat.focused, Some((0, 10)));
        assert_eq!(element_text(&rt, "busy-readout-label"), "Senin, 10.00:");
        assert_eq!(element_text(&rt, "busy-readout-value"), "5 trx");

        rt.key(KeyEvent::from(Key::Down));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.heat.focused, Some((1, 10)));
        assert_eq!(element_text(&rt, "busy-readout-label"), "Selasa, 10.00:");

        // End lompat ke jam 23, Home kembali ke jam 00, Escape menghapus fokus.
        rt.key(KeyEvent::from(Key::End));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.heat.focused, Some((1, 23)));
        assert_eq!(element_text(&rt, "busy-readout-label"), "Selasa, 23.00:");

        rt.key(KeyEvent::from(Key::Home));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.heat.focused, Some((1, 0)));

        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.heat.focused, None);
    }

    #[test]
    fn format_heatmap_cell_label_pads_hours() {
        assert_eq!(
            format_heatmap_cell_label(0, 7, "4 trx"),
            "Senin, 07.00: 4 trx"
        );
        assert_eq!(
            format_heatmap_cell_label(6, 21, "19 trx"),
            "Minggu, 21.00: 19 trx"
        );
    }

    #[test]
    fn headless_heatmap_empty_state_renders_cleanly() {
        let state = HeatmapHarness::default();
        let mut rt = Runtime::new(state, heatmap_view, (760.0, 240.0), Env::new(false, 1.0))
            .strict_keys(true);
        rt.frame(0.0);
        assert!(rt.find("busy-empty").is_some());
        assert!(rt.find("busy-grid").is_none());
    }
}
