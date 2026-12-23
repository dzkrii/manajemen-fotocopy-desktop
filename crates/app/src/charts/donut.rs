//! Komponen grafik donat interaktif ([`DonutChart`] / [`donut`]).
//!
//! Menggambar irisan cincin memakai [`rune::Shape`] & [`rune::canvas`], menyinkronkan
//! hover, fokus keyboard, dan klik antara cincin donat dan daftar legenda, serta
//! menampilkan persentase + nama kategori di bagian tengah saat aktif.

use std::cmp::Ordering;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use rune::tok::motion;
use rune::{
    Color, Cursor, El, FillRule, Key, KeyEvent, LiveRegion, Path, Shape, Spring, TextStyle,
    Transition, Tx, canvas, col, el, row, text,
};

use crate::format::format_qty;
use crate::theme::ThemeTokens;

use super::legend::{LegendItemHook, build_donut_legend};
use super::{dim_color, format_percent_id};

/// Ukuran diameter standar cincin donat (dalam poin logika).
pub const DEFAULT_DONUT_SIZE: f32 = 176.0;
/// Batas bawaan jumlah irisan sebelum sisanya digabung ke `"Lainnya"`.
pub const DEFAULT_DONUT_MAX_SLICES: usize = 6;
/// Sudut awal irisan pertama (jam 12 = `-π/2` radian).
const START_ANGLE: f32 = -FRAC_PI_2;
/// Celah sudut standar antar irisan saat ada lebih dari satu kategori.
const DEFAULT_SLICE_GAP_RAD: f32 = 0.028;
/// Lebar langkah sudut maksimum saat meratakan busur lingkaran.
const MAX_ARC_STEP_RAD: f32 = PI / 48.0;

type RingHook = Rc<dyn Fn(El, Vec<DonutSlice>) -> El>;
type FormatFn = Rc<dyn Fn(f64) -> String>;

/// Satu baris data masukan untuk [`DonutChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct DonutRow {
    pub label: String,
    pub value: f64,
}

impl DonutRow {
    /// Membuat baris data baru dengan label kategori dan nilai numerik.
    pub fn new(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
        }
    }
}

/// Irisan donat yang sudah dinormalisasi, dihitung persentase, sudut, dan warnanya.
#[derive(Clone, Debug, PartialEq)]
pub struct DonutSlice {
    pub label: String,
    pub value: f64,
    pub share_pct: f64,
    /// Sudut awal busur (radian searah jarum jam, jam 12 = `-π/2`).
    pub start_angle: f32,
    /// Sudut akhir busur (radian searah jarum jam).
    pub end_angle: f32,
    pub color: Color,
}

/// State interaksi [`DonutChart`] yang dipegang oleh aplikasi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DonutState {
    pub hovered: Option<usize>,
    pub focused: Option<usize>,
    pub pinned: Option<usize>,
}

impl DonutState {
    /// Mengembalikan indeks irisan yang sedang aktif (`hovered`, lalu `focused`, lalu `pinned`).
    pub fn active_index(&self, slice_count: usize) -> Option<usize> {
        self.hovered
            .filter(|&i| i < slice_count)
            .or_else(|| self.focused.filter(|&i| i < slice_count))
            .or_else(|| self.pinned.filter(|&i| i < slice_count))
    }

    /// Menjungkit status pin irisan `index`: menyala bila belum ter-pin, mati bila sudah.
    pub fn toggle_pin(&mut self, index: usize) {
        self.pinned = if self.pinned == Some(index) {
            None
        } else {
            Some(index)
        };
    }

    /// Menghapus state hover.
    pub fn clear_hover(&mut self) {
        self.hovered = None;
    }

    /// Menghapus state fokus keyboard.
    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    /// Mereset seluruh state interaksi.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

fn is_lainnya(label: &str) -> bool {
    label.trim().eq_ignore_ascii_case("lainnya")
}

/// Menyaring baris positif yang valid, mengurutkan menurun dengan `"Lainnya"` selalu di akhir,
/// lalu menggabungkan irisan berlebih di luar `max_slices` menjadi satu entri `"Lainnya"`.
pub fn prepare_donut_rows(rows: &[DonutRow], max_slices: usize) -> Vec<DonutRow> {
    let cap = max_slices.max(1);
    let mut regular: Vec<DonutRow> = Vec::new();
    let mut others_sum = 0.0_f64;
    let mut has_explicit_others = false;

    for row in rows {
        if !row.value.is_finite() || row.value <= 0.0 {
            continue;
        }
        if is_lainnya(&row.label) {
            has_explicit_others = true;
            others_sum += row.value;
        } else {
            regular.push(row.clone());
        }
    }

    regular.sort_by(|a, b| {
        b.value
            .partial_cmp(&a.value)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.label.cmp(&b.label))
    });

    if regular.is_empty() && !has_explicit_others {
        return Vec::new();
    }

    if has_explicit_others {
        let keep_regular = cap.saturating_sub(1);
        if regular.len() > keep_regular {
            others_sum += regular.drain(keep_regular..).map(|r| r.value).sum::<f64>();
        }
        if others_sum > 0.0 {
            regular.push(DonutRow::new("Lainnya", others_sum));
        }
        return regular;
    }

    if regular.len() > cap {
        let keep_regular = cap.saturating_sub(1);
        let folded: f64 = regular.drain(keep_regular..).map(|r| r.value).sum();
        if folded > 0.0 {
            regular.push(DonutRow::new("Lainnya", folded));
        }
    }

    regular
}

/// Menghitung geometri sudut, persentase porsi, dan warna tiap irisan donat dari baris terurut.
pub fn compute_donut_slices(
    rows: &[DonutRow],
    palette: &[Color],
    gap_radians: f32,
) -> Vec<DonutSlice> {
    let valid: Vec<&DonutRow> = rows
        .iter()
        .filter(|r| r.value.is_finite() && r.value > 0.0)
        .collect();
    let total: f64 = valid.iter().map(|r| r.value).sum();
    if valid.is_empty() || !total.is_finite() || total <= 0.0 {
        return Vec::new();
    }

    let fallback = [Color::srgb(0x257de0)];
    let colors = if palette.is_empty() {
        &fallback[..]
    } else {
        palette
    };
    let count = valid.len();
    let safe_gap = if gap_radians.is_finite() && gap_radians > 0.0 {
        gap_radians
    } else {
        0.0
    };

    let mut cursor = START_ANGLE;
    let mut slices = Vec::with_capacity(count);
    for (i, row) in valid.into_iter().enumerate() {
        let frac = row.value / total;
        let share_pct = frac * 100.0;
        let sweep = (frac as f32) * TAU;
        let (start_angle, end_angle) = if count == 1 {
            (START_ANGLE, START_ANGLE + TAU)
        } else {
            let g = safe_gap.min(sweep * 0.35);
            (cursor + g * 0.5, cursor + sweep - g * 0.5)
        };
        cursor += sweep;
        slices.push(DonutSlice {
            label: row.label.clone(),
            value: row.value,
            share_pct,
            start_angle,
            end_angle,
            color: colors[i % colors.len()],
        });
    }
    slices
}

fn circle_polygon(center: [f32; 2], radius: f32, steps: usize) -> Vec<[f32; 2]> {
    let mut pts = Vec::with_capacity(steps);
    for i in 0..steps {
        let theta = START_ANGLE + TAU * (i as f32 / steps as f32);
        let (sin, cos) = theta.sin_cos();
        pts.push([center[0] + radius * cos, center[1] + radius * sin]);
    }
    pts
}

fn annular_sector_polygon(
    center: [f32; 2],
    inner_r: f32,
    outer_r: f32,
    start_angle: f32,
    end_angle: f32,
) -> Vec<[f32; 2]> {
    let sweep = (end_angle - start_angle).max(0.0);
    let steps = ((sweep / MAX_ARC_STEP_RAD).ceil() as usize).clamp(3, 128);
    let mut pts = Vec::with_capacity((steps + 1) * 2);

    for i in 0..=steps {
        let theta = start_angle + sweep * (i as f32 / steps as f32);
        let (sin, cos) = theta.sin_cos();
        pts.push([center[0] + outer_r * cos, center[1] + outer_r * sin]);
    }
    for i in (0..=steps).rev() {
        let theta = start_angle + sweep * (i as f32 / steps as f32);
        let (sin, cos) = theta.sin_cos();
        pts.push([center[0] + inner_r * cos, center[1] + inner_r * sin]);
    }
    pts
}

/// Membangun [`Shape`] cincin donat (track latar + seluruh irisan) dalam kotak `box_size × box_size`.
pub fn build_donut_shape(
    slices: &[DonutSlice],
    box_size: f32,
    track_color: Color,
    active: Option<usize>,
) -> Shape {
    let size = if box_size.is_finite() && box_size > 1.0 {
        box_size
    } else {
        DEFAULT_DONUT_SIZE
    };
    let center = [size * 0.5, size * 0.5];
    let outer_r = size * 0.44;
    let inner_r = size * 0.285;

    let track_path = Path::new()
        .polygon(circle_polygon(center, outer_r, 72))
        .polygon(circle_polygon(center, inner_r, 72));
    let mut shape = Shape::with_capacity(slices.len() + 1).fill_path_with(
        &track_path,
        FillRule::EvenOdd,
        track_color,
    );

    if slices.is_empty() {
        return shape;
    }

    for (i, slice) in slices.iter().enumerate() {
        let is_active = active == Some(i);
        let is_dim = active.is_some() && !is_active;
        let r_out = if is_active {
            outer_r + size * 0.032
        } else {
            outer_r
        };
        let r_in = if is_active {
            (inner_r - size * 0.012).max(4.0)
        } else {
            inner_r
        };
        let color = if is_dim {
            dim_color(slice.color, 0.35)
        } else {
            slice.color
        };

        if slices.len() == 1 || (slice.end_angle - slice.start_angle) >= TAU - 1e-4 {
            let full_path = Path::new()
                .polygon(circle_polygon(center, r_out, 84))
                .polygon(circle_polygon(center, r_in, 84));
            shape = shape.fill_path_with(&full_path, FillRule::EvenOdd, color);
        } else {
            let poly =
                annular_sector_polygon(center, r_in, r_out, slice.start_angle, slice.end_angle);
            shape = shape.fill(poly, color);
        }
    }

    shape
}

/// Menguji titik lokal `(x, y)` di dalam elemen berukuran `(width, height)` terhadap irisan donat.
/// Mengembalikan `Some(index)` jika titik berada di pita cincin irisan tersebut.
pub fn hit_test_donut_slice(
    slices: &[DonutSlice],
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> Option<usize> {
    if slices.is_empty()
        || !x.is_finite()
        || !y.is_finite()
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
    {
        return None;
    }

    let min_dim = width.min(height);
    let dx = x - width * 0.5;
    let dy = y - height * 0.5;
    let dist = dx.hypot(dy);
    let inner_hit = min_dim * 0.25;
    let outer_hit = min_dim * 0.49;
    if dist < inner_hit || dist > outer_hit {
        return None;
    }

    if slices.len() == 1 {
        return Some(0);
    }

    let rel_angle = (dy.atan2(dx) - START_ANGLE).rem_euclid(TAU);
    let half_gap_tol = DEFAULT_SLICE_GAP_RAD * 0.55;
    for (i, slice) in slices.iter().enumerate() {
        let s = (slice.start_angle - START_ANGLE).clamp(0.0, TAU);
        let e = (slice.end_angle - START_ANGLE).clamp(0.0, TAU);
        if rel_angle + half_gap_tol >= s && rel_angle <= e + half_gap_tol {
            return Some(i);
        }
    }
    None
}

/// Menghitung titik pusat koordinat lokal untuk irisan ke-`index` (berguna untuk layout/test).
pub fn donut_slice_midpoint(slices: &[DonutSlice], index: usize, size: f32) -> Option<[f32; 2]> {
    let slice = slices.get(index)?;
    let mid_angle = (slice.start_angle + slice.end_angle) * 0.5;
    let mid_r = size * 0.355;
    let (sin, cos) = mid_angle.sin_cos();
    Some([size * 0.5 + mid_r * cos, size * 0.5 + mid_r * sin])
}

/// Pembangun komponen grafik donat interaktif dengan legenda tersinkronisasi.
pub struct DonutChart<'a> {
    key: String,
    rows: &'a [DonutRow],
    state: DonutState,
    tokens: &'a ThemeTokens,
    label: String,
    empty_message: String,
    size: f32,
    max_slices: usize,
    format_value: FormatFn,
    palette: Option<Vec<Color>>,
    reduced_motion: bool,
    ring_hook: Option<RingHook>,
    legend_hook: Option<LegendItemHook>,
}

impl<'a> DonutChart<'a> {
    /// Membuat builder `DonutChart` baru dengan data, state, dan token tema.
    pub fn new(
        key: impl Into<String>,
        rows: &'a [DonutRow],
        state: DonutState,
        tokens: &'a ThemeTokens,
    ) -> Self {
        Self {
            key: key.into(),
            rows,
            state,
            tokens,
            label: "Komposisi".to_string(),
            empty_message: "Belum ada data.".to_string(),
            size: DEFAULT_DONUT_SIZE,
            max_slices: DEFAULT_DONUT_MAX_SLICES,
            format_value: Rc::new(|v| format_qty(Some(v), 0)),
            palette: None,
            reduced_motion: false,
            ring_hook: None,
            legend_hook: None,
        }
    }

    /// Menetapkan label aksesibilitas grafik.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Menetapkan pesan saat data kosong.
    pub fn empty_message(mut self, message: impl Into<String>) -> Self {
        self.empty_message = message.into();
        self
    }

    /// Menetapkan diameter cincin donat dalam poin logika (bawaan `168.0`).
    pub fn size(mut self, size: f32) -> Self {
        if size.is_finite() && size >= 64.0 {
            self.size = size;
        }
        self
    }

    /// Menetapkan jumlah maksimal irisan sebelum sisanya digabung sebagai `"Lainnya"` (bawaan `6`).
    pub fn max_slices(mut self, max_slices: usize) -> Self {
        self.max_slices = max_slices.max(1);
        self
    }

    /// Menetapkan pemformat nilai untuk total tengah, tooltip, dan legenda.
    pub fn format_value(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format_value = Rc::new(f);
        self
    }

    /// Mengganti palet warna irisan (bawaan memakai `tokens.charts.series`).
    pub fn palette(mut self, colors: impl Into<Vec<Color>>) -> Self {
        self.palette = Some(colors.into());
        self
    }

    /// Memaksa mode hemat gerak secara eksplisit (Rune juga menghormati preferensi sistem).
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    /// Menghubungkan state [`DonutState`] milik aplikasi untuk interaksi hover, fokus, dan klik.
    pub fn on_state<S: 'static>(
        mut self,
        accessor: impl Fn(&mut S) -> &mut DonutState + Clone + 'static,
    ) -> Self {
        let key_base = self.key.clone();
        let ring_acc = accessor.clone();
        self.ring_hook = Some(Rc::new(move |ring_el: El, slices: Vec<DonutSlice>| {
            let len = slices.len();
            let s_move = slices.clone();
            let s_press = slices;
            let acc_move = ring_acc.clone();
            let acc_leave = ring_acc.clone();
            let acc_focus = ring_acc.clone();
            let acc_press = ring_acc.clone();
            let acc_key = ring_acc.clone();

            ring_el
                .on_pointer_move_local(move |app: &mut S, p, tx| {
                    let hit = hit_test_donut_slice(&s_move, p.x, p.y, p.w, p.h);
                    let st = acc_move(app);
                    if st.hovered != hit {
                        st.hovered = hit;
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                })
                .on_hover_change(move |app: &mut S, inside, tx| {
                    if !inside {
                        let st = acc_leave(app);
                        if st.hovered.is_some() {
                            st.hovered = None;
                            tx.instant();
                        } else {
                            tx.live_only();
                        }
                    } else {
                        tx.live_only();
                    }
                })
                .on_focus_change(move |app: &mut S, focused, tx| {
                    let st = acc_focus(app);
                    if focused && tx.focus_visible() {
                        if st.focused.is_none() && len > 0 {
                            st.focused = Some(st.pinned.filter(|&i| i < len).unwrap_or(0));
                        }
                        tx.instant();
                    } else if !focused {
                        if st.focused.is_some() {
                            st.focused = None;
                            tx.instant();
                        } else {
                            tx.live_only();
                        }
                    } else {
                        tx.live_only();
                    }
                })
                .on_press(move |app: &mut S, tx: &mut Tx| {
                    let press_pt = tx.press_point();
                    let hit = press_pt
                        .and_then(|p| hit_test_donut_slice(&s_press, p.x, p.y, p.w, p.h));
                    let st = acc_press(app);
                    if press_pt.is_some() {
                        st.focused = None;
                    }
                    if let Some(idx) = hit {
                        st.toggle_pin(idx);
                    } else if press_pt.is_none() {
                        if let Some(idx) = st.focused.or(st.hovered).filter(|&i| i < len) {
                            st.toggle_pin(idx);
                        }
                    } else {
                        st.pinned = None;
                    }
                    tx.instant();
                })
                .on_key(move |app: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    if len == 0 {
                        return false;
                    }
                    let st = acc_key(app);
                    match &ev.key {
                        Key::Right | Key::Down => {
                            let next = match st.focused {
                                Some(cur) => (cur + 1) % len,
                                None => 0,
                            };
                            st.focused = Some(next);
                            tx.instant();
                            true
                        }
                        Key::Left | Key::Up => {
                            let prev = match st.focused {
                                Some(cur) => (cur + len - 1) % len,
                                None => len - 1,
                            };
                            st.focused = Some(prev);
                            tx.instant();
                            true
                        }
                        Key::Home => {
                            st.focused = Some(0);
                            tx.instant();
                            true
                        }
                        Key::End => {
                            st.focused = Some(len - 1);
                            tx.instant();
                            true
                        }
                        Key::Enter => {
                            if let Some(idx) = st.focused.or(st.hovered).filter(|&i| i < len) {
                                st.toggle_pin(idx);
                                tx.instant();
                                true
                            } else {
                                false
                            }
                        }
                        Key::Text(t) if t == " " => {
                            if let Some(idx) = st.focused.or(st.hovered).filter(|&i| i < len) {
                                st.toggle_pin(idx);
                                tx.instant();
                                true
                            } else {
                                false
                            }
                        }
                        Key::Escape => {
                            st.clear();
                            tx.instant();
                            true
                        }
                        _ => false,
                    }
                })
        }));

        let legend_acc = accessor;
        self.legend_hook = Some(Rc::new(move |item_el: El, idx: usize, len: usize| {
            let acc_hover = legend_acc.clone();
            let acc_focus = legend_acc.clone();
            let acc_press = legend_acc.clone();
            let acc_key = legend_acc.clone();
            let kb_key = key_base.clone();

            item_el
                .on_hover_change(move |app: &mut S, inside, tx| {
                    let st = acc_hover(app);
                    if inside {
                        st.hovered = Some(idx);
                        tx.instant();
                    } else if st.hovered == Some(idx) {
                        st.hovered = None;
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                })
                .on_focus_change(move |app: &mut S, focused, tx| {
                    let st = acc_focus(app);
                    if focused && tx.focus_visible() {
                        st.focused = Some(idx);
                        tx.instant();
                    } else if !focused && st.focused == Some(idx) {
                        st.focused = None;
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                })
                .on_press(move |app: &mut S, tx: &mut Tx| {
                    let st = acc_press(app);
                    if tx.press_point().is_some() {
                        st.focused = None;
                    }
                    st.toggle_pin(idx);
                    tx.instant();
                })
                .on_key(move |app: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    if len == 0 {
                        return false;
                    }
                    let st = acc_key(app);
                    match &ev.key {
                        Key::Down | Key::Right => {
                            let next = (idx + 1) % len;
                            st.focused = Some(next);
                            tx.focus(format!("{kb_key}-legend-{next}"), true);
                            tx.instant();
                            true
                        }
                        Key::Up | Key::Left => {
                            let prev = (idx + len - 1) % len;
                            st.focused = Some(prev);
                            tx.focus(format!("{kb_key}-legend-{prev}"), true);
                            tx.instant();
                            true
                        }
                        Key::Home => {
                            st.focused = Some(0);
                            tx.focus(format!("{kb_key}-legend-0"), true);
                            tx.instant();
                            true
                        }
                        Key::End => {
                            let last = len - 1;
                            st.focused = Some(last);
                            tx.focus(format!("{kb_key}-legend-{last}"), true);
                            tx.instant();
                            true
                        }
                        Key::Escape => {
                            st.clear();
                            tx.instant();
                            true
                        }
                        _ => false,
                    }
                })
        }));

        self
    }

    /// Merakit komponen [`DonutChart`] menjadi elemen Rune [`El`].
    pub fn build(self) -> El {
        let prepared = prepare_donut_rows(self.rows, self.max_slices);
        let palette = self
            .palette
            .as_deref()
            .unwrap_or(&self.tokens.charts.series);
        let slices = compute_donut_slices(&prepared, palette, DEFAULT_SLICE_GAP_RAD);

        let enter_transition = if self.reduced_motion {
            Transition::none()
        } else {
            Transition::scale(0.95)
                .combined(Transition::opacity())
                .springs(motion::pair::SETTLE)
        };
        let state_motion = if self.reduced_motion {
            Spring::NONE
        } else {
            motion::SNAP
        };

        if slices.is_empty() {
            let empty_shape = build_donut_shape(&[], self.size, self.tokens.bg_hover, None);
            let empty_ring = el()
                .size(self.size, self.size)
                .child(
                    canvas(empty_shape.view_box(self.size, self.size))
                        .w_full()
                        .h_full()
                        .a11y_hidden(),
                )
                .child(
                    col()
                        .absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        .center()
                        .a11y_hidden()
                        .child(
                            text("–")
                                .font(TextStyle::new(16.0, 600.0))
                                .color(self.tokens.text_muted),
                        ),
                );
            return row()
                .key(format!("{}-empty", self.key))
                .role("region")
                .label(format!("{}: {}", self.label, self.empty_message))
                .w_full()
                .gap(16.0)
                .items_center()
                .child(empty_ring)
                .child(
                    text(&self.empty_message)
                        .font(TextStyle::new(13.0, 400.0))
                        .color(self.tokens.text_muted)
                        .wrap(),
                );
        }

        let total: f64 = slices.iter().map(|s| s.value).sum();
        let active = self.state.active_index(slices.len());
        let shape = build_donut_shape(&slices, self.size, self.tokens.bg_hover, active);

        let (top_str, bottom_str, center_a11y) = match active.and_then(|i| slices.get(i)) {
            Some(s) => {
                let pct = format_percent_id(s.share_pct);
                let spoken_pct = format_qty(Some(s.share_pct), 1);
                let a11y = format!("{}: {} persen", s.label, spoken_pct);
                (pct, s.label.clone(), a11y)
            }
            None => {
                let total_str = (self.format_value)(total);
                let a11y = format!("Total: {total_str}");
                ("Total".to_string(), total_str, a11y)
            }
        };

        let center_box = col()
            .key(format!("{}-center", self.key))
            .role("status")
            .live_region(LiveRegion::Polite)
            .label(center_a11y)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .px(self.size * 0.23)
            .center()
            .gap(2.0)
            .child(
                text(top_str)
                    .key(format!("{}-center-top", self.key))
                    .font(if active.is_some() {
                        TextStyle::new(20.0, 700.0).features("'tnum' 1")
                    } else {
                        TextStyle::new(11.0, 500.0)
                    })
                    .color(if active.is_some() {
                        self.tokens.text_primary
                    } else {
                        self.tokens.text_muted
                    })
                    .single_line(),
            )
            .child(
                text(bottom_str)
                    .key(format!("{}-center-bottom", self.key))
                    .font(if active.is_some() {
                        TextStyle::new(12.0, 500.0)
                    } else {
                        TextStyle::new(12.0, 700.0).features("'tnum' 1")
                    })
                    .color(if active.is_some() {
                        self.tokens.text_secondary
                    } else {
                        self.tokens.text_primary
                    })
                    .truncate(),
            );

        let mut ring = el()
            .key(format!("{}-ring", self.key))
            .role("group")
            .label(format!(
                "{} (gunakan panah dan Enter untuk memilih irisan)",
                self.label
            ))
            .focusable(true)
            .focus_ring(2.0, 2.0, self.tokens.focus_ring)
            .radius(self.size * 0.5)
            .cursor(Cursor::Pointer)
            .size(self.size, self.size)
            .child(
                canvas(shape.view_box(self.size, self.size))
                    .key(format!("{}-canvas", self.key))
                    .w_full()
                    .h_full()
                    .a11y_hidden(),
            )
            .child(center_box);

        if let Some(hook) = self.ring_hook {
            ring = hook(ring, slices.clone());
        }

        let legend = build_donut_legend(
            &self.key,
            &self.label,
            &slices,
            self.state,
            self.tokens,
            self.format_value.as_ref(),
            self.legend_hook.as_ref(),
        );

        row()
            .key(self.key)
            .role("region")
            .label(self.label)
            .w_full()
            .gap(20.0)
            .items_center()
            .flex_wrap()
            .motion(state_motion)
            .transition(enter_transition)
            .child(ring)
            .child(legend)
    }
}

/// Fungsi ringkas untuk membangun [`DonutChart`] interaktif dari data, state, dan token tema.
pub fn donut<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    rows: &[DonutRow],
    state: DonutState,
    tokens: &ThemeTokens,
    format_value: impl Fn(f64) -> String + 'static,
    on_state: impl Fn(&mut S) -> &mut DonutState + Clone + 'static,
) -> El {
    DonutChart::new(key, rows, state, tokens)
        .label(label)
        .format_value(format_value)
        .on_state(on_state)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::format_rupiah;
    use crate::theme::{ThemeId, theme_tokens};
    use rune::{Cx, Env, Runtime};

    #[test]
    fn prepare_donut_rows_keeps_lainnya_last_and_folds_excess() {
        let rows = vec![
            DonutRow::new("Lainnya", 900.0),
            DonutRow::new("Print", 300.0),
            DonutRow::new("Fotocopy", 500.0),
            DonutRow::new("Scan", 200.0),
            DonutRow::new("Jilid", 150.0),
            DonutRow::new("Laminating", 100.0),
            DonutRow::new("ATK", 50.0),
            DonutRow::new("Nol", 0.0),
            DonutRow::new("Negatif", -10.0),
            DonutRow::new("NaN", f64::NAN),
        ];

        let prepared = prepare_donut_rows(&rows, 6);
        assert_eq!(prepared.len(), 6);
        assert_eq!(prepared[0].label, "Fotocopy");
        assert_eq!(prepared[1].label, "Print");
        assert_eq!(prepared[2].label, "Scan");
        assert_eq!(prepared[3].label, "Jilid");
        assert_eq!(prepared[4].label, "Laminating");
        assert_eq!(prepared[5].label, "Lainnya");
        assert!((prepared[5].value - 950.0).abs() < 1e-6);
    }

    #[test]
    fn prepare_donut_rows_keeps_lainnya_last_even_below_limit() {
        let rows = vec![
            DonutRow::new("Lainnya", 500.0),
            DonutRow::new("Tunai", 100.0),
            DonutRow::new("QRIS", 250.0),
        ];
        let prepared = prepare_donut_rows(&rows, 6);
        assert_eq!(
            prepared.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(),
            vec!["QRIS", "Tunai", "Lainnya"]
        );
    }

    #[test]
    fn compute_donut_slices_angles_sum_and_hit_test() {
        let tokens = theme_tokens(ThemeId::Terang);
        let rows = vec![
            DonutRow::new("Tunai", 50.0),
            DonutRow::new("QRIS", 30.0),
            DonutRow::new("Transfer", 20.0),
        ];
        let slices = compute_donut_slices(&rows, &tokens.charts.series, DEFAULT_SLICE_GAP_RAD);
        assert_eq!(slices.len(), 3);
        assert!((slices[0].share_pct - 50.0).abs() < 1e-6);
        assert!((slices[1].share_pct - 30.0).abs() < 1e-6);
        assert!((slices[2].share_pct - 20.0).abs() < 1e-6);

        let total_span: f32 = slices
            .iter()
            .map(|s| s.end_angle - s.start_angle)
            .sum::<f32>()
            + 3.0 * DEFAULT_SLICE_GAP_RAD;
        assert!((total_span - TAU).abs() < 1e-4);

        let size = 168.0;
        for idx in 0..slices.len() {
            let [mx, my] = donut_slice_midpoint(&slices, idx, size).unwrap();
            assert_eq!(hit_test_donut_slice(&slices, mx, my, size, size), Some(idx));
        }
        // Pusat lubang donat dan sudut luar tidak mengenai irisan.
        assert_eq!(hit_test_donut_slice(&slices, size * 0.5, size * 0.5, size, size), None);
        assert_eq!(hit_test_donut_slice(&slices, 2.0, 2.0, size, size), None);
    }

    #[test]
    fn single_slice_donut_hits_all_around_ring() {
        let tokens = theme_tokens(ThemeId::Gelap);
        let rows = vec![DonutRow::new("Tunai", 100.0)];
        let slices = compute_donut_slices(&rows, &tokens.charts.series, DEFAULT_SLICE_GAP_RAD);
        assert_eq!(slices.len(), 1);
        assert!((slices[0].end_angle - slices[0].start_angle - TAU).abs() < 1e-5);
        assert_eq!(hit_test_donut_slice(&slices, 140.0, 84.0, 168.0, 168.0), Some(0));
        assert_eq!(hit_test_donut_slice(&slices, 84.0, 84.0, 168.0, 168.0), None);
    }

    #[derive(Default)]
    struct DonutHarness {
        donut: DonutState,
        rows: Vec<DonutRow>,
    }

    fn donut_view(s: &DonutHarness, _: &mut Cx<DonutHarness>) -> El {
        let tokens = theme_tokens(ThemeId::Terang);
        col().padding(20.0).child(
            DonutChart::new("pay", &s.rows, s.donut, &tokens)
                .label("Metode pembayaran")
                .format_value(|v| format_rupiah(Some(v)))
                .reduced_motion(true)
                .on_state(|st: &mut DonutHarness| &mut st.donut)
                .build(),
        )
    }

    fn element_text(rt: &Runtime<DonutHarness>, key: &str) -> String {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
            .unwrap_or_default()
    }

    fn element_rect(rt: &Runtime<DonutHarness>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key:?}"))
            .rect
    }

    #[test]
    fn headless_donut_hover_focus_and_click_update_center_label() {
        let state = DonutHarness {
            donut: DonutState::default(),
            rows: vec![
                DonutRow::new("Tunai", 600_000.0),
                DonutRow::new("QRIS", 300_000.0),
                DonutRow::new("Transfer", 100_000.0),
            ],
        };
        let mut rt = Runtime::new(state, donut_view, (560.0, 260.0), Env::new(false, 1.0))
            .strict_keys(true);
        rt.frame(0.0);

        // Keadaan awal menampilkan Total.
        assert_eq!(element_text(&rt, "pay-center-top"), "Total");
        assert_eq!(element_text(&rt, "pay-center-bottom"), "Rp 1.000.000");

        // Hover pada irisan kedua (QRIS = 30%) di cincin donat mengubah label tengah.
        let tokens = theme_tokens(ThemeId::Terang);
        let slices = compute_donut_slices(&rt.state.rows, &tokens.charts.series, DEFAULT_SLICE_GAP_RAD);
        let ring_rect = element_rect(&rt, "pay-ring");
        let [mx, my] = donut_slice_midpoint(&slices, 1, ring_rect[2]).unwrap();
        rt.pointer_move(ring_rect[0] + mx, ring_rect[1] + my);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.hovered, Some(1));
        assert_eq!(element_text(&rt, "pay-center-top"), "30%");
        assert_eq!(element_text(&rt, "pay-center-bottom"), "QRIS");

        // Klik pada irisan kedua mem-pin irisan itu sehingga tetap tampil saat pointer keluar.
        rt.pointer_down(ring_rect[0] + mx, ring_rect[1] + my);
        rt.pointer_up(ring_rect[0] + mx, ring_rect[1] + my);
        rt.pointer_move(2.0, 2.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.hovered, None);
        assert_eq!(rt.state.donut.pinned, Some(1));
        assert_eq!(element_text(&rt, "pay-center-top"), "30%");
        assert_eq!(element_text(&rt, "pay-center-bottom"), "QRIS");

        // Hover pada item legenda pertama ("Tunai") mempratinjau 60% sementara, lalu kembali ke pin QRIS.
        let (lx, ly) = rt.find("pay-legend-0").expect("legend 0 should exist");
        rt.pointer_move(lx, ly);
        rt.frame(1.0 / 60.0);
        assert_eq!(element_text(&rt, "pay-center-top"), "60%");
        assert_eq!(element_text(&rt, "pay-center-bottom"), "Tunai");

        // Klik legenda 0 menukar pin ke Tunai, klik lagi melepaskan pin kembali ke Total.
        rt.pointer_down(lx, ly);
        rt.pointer_up(lx, ly);
        rt.pointer_move(2.0, 2.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.pinned, Some(0));
        assert_eq!(element_text(&rt, "pay-center-top"), "60%");

        rt.pointer_down(lx, ly);
        rt.pointer_up(lx, ly);
        rt.pointer_move(2.0, 2.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.pinned, None);
        assert_eq!(rt.state.donut.hovered, None);
        assert_eq!(element_text(&rt, "pay-center-top"), "Total");

        // Klik di luar elemen untuk menghapus fokus sebelumnya, lalu uji navigasi keyboard penuh.
        rt.pointer_down(2.0, 2.0);
        rt.pointer_up(2.0, 2.0);
        rt.frame(1.0 / 60.0);

        // Navigasi keyboard pada cincin donat (Tab + panah + Enter).
        rt.key(KeyEvent::from(Key::Tab));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.focused, Some(0));
        assert_eq!(element_text(&rt, "pay-center-top"), "60%");

        rt.key(KeyEvent::from(Key::Right));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.focused, Some(1));
        assert_eq!(element_text(&rt, "pay-center-top"), "30%");
        assert_eq!(element_text(&rt, "pay-center-bottom"), "QRIS");

        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.pinned, Some(1));

        // Tab pindah ke item legenda pertama dan memperbarui label tengah.
        rt.key(KeyEvent::from(Key::Tab));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.focused, Some(0));
        assert_eq!(element_text(&rt, "pay-center-top"), "60%");
        assert_eq!(element_text(&rt, "pay-center-bottom"), "Tunai");

        // Panah bawah di legenda pindah ke QRIS, Enter menge-pin QRIS, Escape membersihkan.
        rt.key(KeyEvent::from(Key::Down));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.focused, Some(1));
        assert_eq!(element_text(&rt, "pay-center-top"), "30%");
        assert_eq!(element_text(&rt, "pay-center-bottom"), "QRIS");

        // Enter pada QRIS yang sudah ter-pin melepas pin; Enter sekali lagi menge-pin kembali.
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.pinned, None);

        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.pinned, Some(1));

        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.donut.pinned, None);
        assert_eq!(rt.state.donut.focused, None);
        assert_eq!(element_text(&rt, "pay-center-top"), "Total");
    }

    #[test]
    fn prepare_donut_rows_empty_when_no_positive_values() {
        let rows = vec![
            DonutRow::new("Nol", 0.0),
            DonutRow::new("Negatif", -5.0),
            DonutRow::new("Tak Hingga", f64::INFINITY),
        ];
        assert!(prepare_donut_rows(&rows, 6).is_empty());
        assert!(prepare_donut_rows(&[], 6).is_empty());
    }

    #[test]
    fn headless_donut_empty_state_renders_cleanly() {
        let state = DonutHarness::default();
        let mut rt = Runtime::new(state, donut_view, (500.0, 220.0), Env::new(false, 1.0))
            .strict_keys(true);
        rt.frame(0.0);
        assert!(rt.find("pay-empty").is_some());
        assert!(rt.find("pay-ring").is_none());
    }
}
