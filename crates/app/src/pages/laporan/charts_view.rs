//! Komponen visualisasi KPI dan grafik khusus halaman Laporan:
//! [`stat_tile`], [`chart_card`], [`trend_chart`], [`bar_list`], serta tabel aksesibilitas heatmap.

use std::cmp::Ordering;

use rune::tok::motion;
use rune::{
    Color, Cursor, El, Key, KeyEvent, LineCap, LiveRegion, Shape, TextStyle, Transition, Tx,
    canvas, col, el, icon, row, text,
};
use rune_kit::{Button, Kit};

use crate::AppState;
use crate::charts::{HEATMAP_DAYS, HEATMAP_HOURS, WEEKDAY_LONG};
use crate::format::format_qty;
use crate::icons;
use crate::pages::body_style;
use crate::theme::ThemeTokens;
use crate::widgets::secondary_button_skin;

const TREND_VIEW_W: f32 = 600.0;
const TREND_VIEW_H: f32 = 190.0;
const TREND_PAD_X: f32 = 20.0;
const TREND_PLOT_W: f32 = 560.0;
const TREND_TOP_Y: f32 = 20.0;
const TREND_BOT_Y: f32 = 170.0;
const TREND_PLOT_H: f32 = 150.0;

#[derive(Clone, Debug)]
pub struct TrendPoint {
    pub label: String,
    pub value: f64,
    pub comparison: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct BarRow {
    pub label: String,
    pub value: f64,
}

#[derive(Clone, Copy)]
pub struct StatTileConfig<'a> {
    pub key: &'a str,
    pub tile_index: usize,
    pub label: &'a str,
    pub value: &'a str,
    pub delta: Option<f64>,
    pub delta_label: &'a str,
    pub sub_summary: Option<&'a str>,
    pub sparkline: &'a [f64],
    pub invert: bool,
    pub table_open: bool,
}

fn sparkline_shape(values: &[f64], line_color: Color) -> Shape {
    let valid: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if valid.is_empty() {
        return Shape::new();
    }
    let min = valid.iter().copied().fold(0.0_f64, f64::min);
    let max = valid.iter().copied().fold(1.0_f64, f64::max);
    let range = (max - min).max(1e-9);
    let n = valid.len();
    let pts: Vec<[f32; 2]> = valid
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = if n == 1 {
                50.0
            } else {
                (i as f32) * 100.0 / ((n - 1) as f32)
            };
            let y = 28.0 - (((v - min) / range) as f32) * 24.0;
            [x, y]
        })
        .collect();

    if pts.len() == 1 {
        Shape::new().line(pts[0], [pts[0][0] + 0.5, pts[0][1]], 3.0, LineCap::Round, line_color)
    } else {
        Shape::new().stroke(pts, 2.0, line_color)
    }
}

/// Kartu metrik KPI (`StatTile`) dengan perbandingan periode sebelumnya dan sparkline opsional.
///
/// Jika `cfg.invert` bernilai `true` (misalnya tingkat pembatalan), penurunan delta diberi warna
/// hijau (`t.success`) dan kenaikan diberi warna merah (`t.danger`), sesuai commit `4b66d15`.
pub fn stat_tile(cfg: StatTileConfig<'_>, t: &ThemeTokens, k: &Kit) -> El {
    let valid_spark: Vec<f64> = cfg
        .sparkline
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    let has_spark = !valid_spark.is_empty();

    let mut head = row()
        .w_full()
        .justify_between()
        .items_start()
        .gap(8.0)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(
                    text(cfg.label)
                        .font(body_style(13.0, 500.0))
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );

    if has_spark {
        let shape = sparkline_shape(&valid_spark, t.charts.series[0]);
        head = head.child(
            col().w(64.0).h(24.0).child(
                canvas(shape.view_box(100.0, 32.0))
                    .size(64.0, 24.0)
                    .a11y_hidden(),
            ),
        );
    }

    let delta_row = match cfg.delta.filter(|d| d.is_finite()) {
        Some(d) => {
            let (arrow, word) = if d > 0.0 {
                ("↑", "Naik")
            } else if d < 0.0 {
                ("↓", "Turun")
            } else {
                ("−", "Tetap")
            };
            let is_good = if cfg.invert { d < 0.0 } else { d > 0.0 };
            let is_bad = if cfg.invert { d > 0.0 } else { d < 0.0 };
            let delta_color = if is_good {
                t.success
            } else if is_bad {
                t.danger
            } else {
                t.text_secondary
            };
            let pct_text = format!("{arrow} {word} {}%", format_qty(Some(d.abs()), 1));

            row()
                .key(format!("{}-delta", cfg.key))
                .w_full()
                .gap(4.0)
                .items_center()
                .child(
                    text(pct_text)
                        .key(format!("{}-delta-text", cfg.key))
                        .font(TextStyle::new(12.0, 600.0).features("'tnum' 1"))
                        .color(delta_color)
                        .single_line(),
                )
                .child(
                    col().grow(1.0).shrink().min_w(0.0).child(
                        text(cfg.delta_label)
                            .font(body_style(12.0, 400.0))
                            .color(t.text_secondary)
                            .wrap(),
                    ),
                )
        }
        None => row().key(format!("{}-delta", cfg.key)).w_full().child(
            text("Tidak ada pembanding")
                .font(body_style(12.0, 400.0))
                .color(t.text_secondary),
        ),
    };

    let mut card = col()
        .key(cfg.key)
        .role("region")
        .label(cfg.label)
        .grow(1.0)
        .min_w(0.0)
        .padding(18.0)
        .gap(8.0)
        .radius(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
        .child(head)
        .child(
            text(cfg.value)
                .key(format!("{}-value", cfg.key))
                .font(TextStyle::new(20.0, 700.0).features("'tnum' 1"))
                .color(t.text_primary)
                .wrap(),
        )
        .child(delta_row);

    if let Some(sub) = cfg.sub_summary {
        card = card.child(
            text(sub)
                .key(format!("{}-summary", cfg.key))
                .font(TextStyle::new(12.0, 500.0).features("'tnum' 1"))
                .color(t.text_muted)
                .wrap(),
        );
    }

    if has_spark {
        let tile_idx = cfg.tile_index;
        let toggle_label = if cfg.table_open {
            "Sembunyikan data tren"
        } else {
            "Lihat data tren"
        };
        card = card.child(
            row()
                .key(format!("{}-spark-toggle", cfg.key))
                .role("button")
                .expanded(cfg.table_open)
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .min_h(28.0)
                .gap(4.0)
                .items_center()
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    if let Some(open) = s.laporan.stat_sparkline_open.get_mut(tile_idx) {
                        *open = !*open;
                        tx.instant();
                    }
                })
                .child(
                    text(toggle_label)
                        .font(body_style(12.0, 500.0))
                        .color(t.text_secondary),
                )
                .child(icon(&icons::CHEVRON_DOWN, 12.0).color(t.text_muted)),
        );

        if cfg.table_open {
            let mut tbl = col()
                .key(format!("{}-spark-table", cfg.key))
                .w_full()
                .mt(4.0)
                .radius(6.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(
                    row()
                        .w_full()
                        .px(8.0)
                        .py(5.0)
                        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                        .justify_between()
                        .child(
                            text("Urutan")
                                .font(body_style(11.0, 600.0))
                                .color(t.text_secondary),
                        )
                        .child(
                            text("Nilai")
                                .font(body_style(11.0, 600.0))
                                .color(t.text_secondary),
                        ),
                );
            for (idx, &val) in valid_spark.iter().enumerate() {
                tbl = tbl.child(
                    row()
                        .w_full()
                        .px(8.0)
                        .py(4.0)
                        .border_sides(
                            if idx + 1 < valid_spark.len() {
                                [0.0, 0.0, 1.0, 0.0]
                            } else {
                                [0.0; 4]
                            },
                            t.border,
                        )
                        .justify_between()
                        .child(
                            text((idx + 1).to_string())
                                .font(TextStyle::new(11.0, 400.0).features("'tnum' 1"))
                                .color(t.text_muted),
                        )
                        .child(
                            text(format_qty(Some(val), 1))
                                .font(TextStyle::new(11.0, 500.0).features("'tnum' 1"))
                                .color(t.text_primary),
                        ),
                );
            }
            card = card.child(tbl);
        }
    }

    let _ = k;
    card
}

pub struct ChartCardProps<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub actions: Option<El>,
    pub table_toggle: Option<(bool, rune::TxHandler)>,
    pub body: El,
}

/// Pembungkus kartu grafik (`ChartCard`) dengan judul, subjudul, slot aksi, dan tombol
/// `"Lihat tabel"` / `"Lihat grafik"` opsional.
pub fn chart_card(props: ChartCardProps<'_>, t: &ThemeTokens, k: &Kit) -> El {
    let mut right = row().gap(8.0).items_center();
    let mut has_right = false;
    if let Some(act) = props.actions {
        right = right.child(act);
        has_right = true;
    }
    if let Some((show_table, handler)) = props.table_toggle {
        let btn_label = if show_table {
            "Lihat grafik"
        } else {
            "Lihat tabel"
        };
        let toggle_btn = Button::new(btn_label)
            .skin(secondary_button_skin(t, k))
            .on_press(handler)
            .build(k)
            .key(format!("{}-view-toggle", props.key));
        right = right.child(toggle_btn);
        has_right = true;
    }

    let mut header = row()
        .w_full()
        .flex_wrap()
        .justify_between()
        .items_start()
        .gap(12.0)
        .child(
            // Lebar dasar judul; tombol turun ke baris berikutnya bila sisa ruang kurang.
            col()
                .grow(1.0)
                .min_w(180.0)
                .gap(4.0)
                .child(
                    text(props.title)
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(
                    text(props.subtitle)
                        .font(body_style(13.0, 400.0))
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    if has_right {
        header = header.child(right);
    }

    col()
        .key(props.key)
        .role("region")
        .label(props.title)
        .w_full()
        .min_w(0.0)
        .padding(20.0)
        .gap(16.0)
        .radius(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
        .child(header)
        .child(props.body)
}

/// Tombol toggle mini bergaya segmented well untuk memilih metrik/pembanding di header kartu grafik.
pub fn mini_toggle<const N: usize>(
    key: &str,
    aria_label: &str,
    options: [(&str, bool, rune::TxHandler); N],
    t: &ThemeTokens,
) -> El {
    let mut track = row()
        .key(key)
        .role("group")
        .label(aria_label)
        .padding(3.0)
        .gap(3.0)
        .radius(6.0)
        .fill(t.tactile_well)
        .border(1.0, t.border);

    for (idx, (label, active, handler)) in options.into_iter().enumerate() {
        let btn = row()
            .key(format!("{key}-opt-{idx}"))
            .role("button")
            .label(label)
            .checked(active)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .min_h(32.0)
            .px(14.0)
            .items_center()
            .radius(6.0)
            .fill(if active {
                t.tactile_raised
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if active { t.tactile_raised } else { t.bg_hover })
            .border(1.0, if active { t.border_strong } else { Color::TRANSPARENT })
            .on_press(handler)
            .child(
                text(label)
                    .font(body_style(12.0, if active { 600.0 } else { 500.0 }))
                    .color(if active {
                        t.text_primary
                    } else {
                        t.text_secondary
                    })
                    .single_line(),
            );
        track = track.child(btn);
    }

    track
}

fn trend_x(i: usize, n: usize) -> f32 {
    if n <= 1 {
        TREND_VIEW_W * 0.5
    } else {
        TREND_PAD_X + (i as f32) * TREND_PLOT_W / ((n - 1) as f32)
    }
}

fn trend_y(v: f64, lo: f64, hi: f64) -> f32 {
    let span = (hi - lo).max(1e-9);
    TREND_BOT_Y - (((v - lo) / span) as f32) * TREND_PLOT_H
}

fn draw_dashed_polyline(mut shape: Shape, pts: &[[f32; 2]], width: f32, color: Color) -> Shape {
    const DASH_LEN: f32 = 6.0;
    const GAP_LEN: f32 = 4.0;
    for seg in pts.windows(2) {
        let [x0, y0] = seg[0];
        let [x1, y1] = seg[1];
        let dx = x1 - x0;
        let dy = y1 - y0;
        let dist = dx.hypot(dy);
        if dist <= 1e-4 {
            continue;
        }
        let ux = dx / dist;
        let uy = dy / dist;
        let mut cursor = 0.0_f32;
        while cursor < dist {
            let end = (cursor + DASH_LEN).min(dist);
            shape = shape.line(
                [x0 + ux * cursor, y0 + uy * cursor],
                [x0 + ux * end, y0 + uy * end],
                width,
                LineCap::Butt,
                color,
            );
            cursor += DASH_LEN + GAP_LEN;
        }
    }
    shape
}

fn build_trend_shape(
    data: &[&TrendPoint],
    active: Option<usize>,
    t: &ThemeTokens,
) -> Shape {
    let mut min_v = 0.0_f64;
    let mut max_v = 1.0_f64;
    for p in data {
        min_v = min_v.min(p.value);
        max_v = max_v.max(p.value);
        if let Some(cmp) = p.comparison.filter(|v| v.is_finite()) {
            min_v = min_v.min(cmp);
            max_v = max_v.max(cmp);
        }
    }

    let mut shape = Shape::new();
    let grid_color = t.border;
    for tick_y in [20.0, 70.0, 120.0, 170.0] {
        shape = shape.line(
            [TREND_PAD_X, tick_y],
            [TREND_PAD_X + TREND_PLOT_W, tick_y],
            1.0,
            LineCap::Butt,
            grid_color,
        );
    }

    let n = data.len();
    let line_pts: Vec<[f32; 2]> = data
        .iter()
        .enumerate()
        .map(|(i, p)| [trend_x(i, n), trend_y(p.value, min_v, max_v)])
        .collect();

    let primary_color = t.charts.series[0];
    if line_pts.len() > 1 {
        let mut area_pts = Vec::with_capacity(line_pts.len() + 2);
        area_pts.push([TREND_PAD_X, TREND_BOT_Y]);
        area_pts.extend_from_slice(&line_pts);
        area_pts.push([TREND_PAD_X + TREND_PLOT_W, TREND_BOT_Y]);
        shape = shape.fill(area_pts, primary_color.alpha(0.14));
    }

    // Seri pembanding putus-putus (periode lalu atau rata-rata 7 hari)
    let cmp_color = t.text_muted;
    let mut run: Vec<[f32; 2]> = Vec::new();
    for (i, p) in data.iter().enumerate() {
        if let Some(cmp) = p.comparison.filter(|v| v.is_finite()) {
            run.push([trend_x(i, n), trend_y(cmp, min_v, max_v)]);
        } else if !run.is_empty() {
            if run.len() == 1 {
                shape = shape.line(
                    run[0],
                    [run[0][0] + 0.5, run[0][1]],
                    2.5,
                    LineCap::Round,
                    cmp_color,
                );
            } else {
                shape = draw_dashed_polyline(shape, &run, 1.8, cmp_color);
            }
            run.clear();
        }
    }
    if !run.is_empty() {
        if run.len() == 1 {
            shape = shape.line(
                run[0],
                [run[0][0] + 0.5, run[0][1]],
                2.5,
                LineCap::Round,
                cmp_color,
            );
        } else {
            shape = draw_dashed_polyline(shape, &run, 1.8, cmp_color);
        }
    }

    if line_pts.len() == 1 {
        shape = shape.line(
            line_pts[0],
            [line_pts[0][0] + 0.5, line_pts[0][1]],
            5.0,
            LineCap::Round,
            primary_color,
        );
    } else {
        shape = shape.stroke(line_pts.clone(), 2.2, primary_color);
    }

    if let Some(idx) = active.filter(|&i| i < n) {
        let ax = trend_x(idx, n);
        let ay = trend_y(data[idx].value, min_v, max_v);
        shape = shape
            .line(
                [ax, TREND_TOP_Y],
                [ax, TREND_BOT_Y],
                1.0,
                LineCap::Butt,
                t.text_muted,
            )
            .line([ax, ay], [ax + 0.1, ay], 8.0, LineCap::Round, t.bg_surface)
            .line(
                [ax, ay],
                [ax + 0.1, ay],
                5.5,
                LineCap::Round,
                primary_color,
            );
    }

    shape
}

fn hit_test_trend_band(x: f32, width: f32, n: usize) -> Option<usize> {
    if n == 0 || !x.is_finite() || !width.is_finite() || width <= 0.0 {
        return None;
    }
    if n == 1 {
        return Some(0);
    }
    let norm_x = (x / width) * TREND_VIEW_W;
    let rel = ((norm_x - TREND_PAD_X) / TREND_PLOT_W).clamp(0.0, 1.0);
    let idx = (rel * ((n - 1) as f32)).round() as usize;
    Some(idx.min(n - 1))
}

pub struct TrendChartProps<'a> {
    pub key: &'a str,
    pub points: &'a [TrendPoint],
    pub comparison_label: &'a str,
    pub reduced_motion: bool,
    pub hovered: Option<usize>,
    pub focused: Option<usize>,
    pub table_open: bool,
    pub on_toggle_table: rune::TxHandler,
}

/// Grafik tren garis + area dengan seri pembanding putus-putus, crosshair interaktif, readout
/// nilai langsung, serta toggle `"Lihat tabel data"`.
pub fn trend_chart(
    props: TrendChartProps<'_>,
    format_value: impl Fn(f64) -> String + 'static,
    t: &ThemeTokens,
) -> El {
    let key = props.key;
    let comparison_label = props.comparison_label;
    let data: Vec<&TrendPoint> = props.points.iter().filter(|p| p.value.is_finite()).collect();
    if data.is_empty() {
        return text("Belum ada data.")
            .font(body_style(13.0, 400.0))
            .color(t.text_muted);
    }

    let n = data.len();
    let active = props
        .hovered
        .filter(|&i| i < n)
        .or_else(|| props.focused.filter(|&i| i < n));
    let shape = build_trend_shape(&data, active, t);

    let enter_transition = if props.reduced_motion {
        Transition::none()
    } else {
        Transition::opacity().springs(motion::pair::SETTLE)
    };

    let plot = canvas(shape.view_box(TREND_VIEW_W, TREND_VIEW_H))
        .key(format!("{key}-canvas"))
        .role("img")
        .label("Grafik tren omzet")
        .focusable(true)
        .focus_ring(2.0, 2.0, t.focus_ring)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(200.0)
        .on_pointer_move_local(move |app: &mut AppState, p, tx| {
            let hit = hit_test_trend_band(p.x, p.w, n);
            if app.laporan.trend_hovered != hit {
                app.laporan.trend_hovered = hit;
                tx.instant();
            } else {
                tx.live_only();
            }
        })
        .on_hover_change(|app: &mut AppState, inside, tx| {
            if !inside && app.laporan.trend_hovered.is_some() {
                app.laporan.trend_hovered = None;
                tx.instant();
            } else {
                tx.live_only();
            }
        })
        .on_focus_change(move |app: &mut AppState, focused, tx| {
            if focused && tx.focus_visible() {
                if app.laporan.trend_focused.is_none() && n > 0 {
                    app.laporan.trend_focused = Some(0);
                }
                tx.instant();
            } else if !focused && app.laporan.trend_focused.is_some() {
                app.laporan.trend_focused = None;
                tx.instant();
            } else {
                tx.live_only();
            }
        })
        .on_key(move |app: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if n == 0 {
                return false;
            }
            match &ev.key {
                Key::Right => {
                    let next = app
                        .laporan
                        .trend_focused
                        .map(|i| (i + 1).min(n - 1))
                        .unwrap_or(0);
                    app.laporan.trend_focused = Some(next);
                    tx.instant();
                    true
                }
                Key::Left => {
                    let prev = app
                        .laporan
                        .trend_focused
                        .map(|i| i.saturating_sub(1))
                        .unwrap_or(n - 1);
                    app.laporan.trend_focused = Some(prev);
                    tx.instant();
                    true
                }
                Key::Home => {
                    app.laporan.trend_focused = Some(0);
                    tx.instant();
                    true
                }
                Key::End => {
                    app.laporan.trend_focused = Some(n - 1);
                    tx.instant();
                    true
                }
                Key::Escape => {
                    app.laporan.trend_focused = None;
                    app.laporan.trend_hovered = None;
                    tx.instant();
                    true
                }
                _ => false,
            }
        });

    let end_labels = row()
        .w_full()
        .justify_between()
        .gap(8.0)
        .child(
            text(&data[0].label)
                .font(body_style(12.0, 400.0))
                .color(t.text_muted),
        )
        .child(
            text(if n > 1 {
                data[n - 1].label.as_str()
            } else {
                ""
            })
            .font(body_style(12.0, 400.0))
            .color(t.text_muted),
        );

    let legend_row = row()
        .w_full()
        .gap(16.0)
        .items_center()
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(el().size(12.0, 3.0).radius(1.5).fill(t.charts.series[0]))
                .child(
                    text("Periode ini")
                        .font(body_style(12.0, 500.0))
                        .color(t.text_secondary),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(el().size(12.0, 2.0).radius(1.0).fill(t.text_muted))
                .child(
                    text(comparison_label)
                        .font(body_style(12.0, 500.0))
                        .color(t.text_secondary),
                ),
        );

    let readout = match active.and_then(|i| data.get(i)) {
        Some(p) => {
            let mut r = row()
                .key(format!("{key}-readout"))
                .role("status")
                .live_region(LiveRegion::Polite)
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .items_center()
                .radius(6.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(
                    text(&p.label)
                        .font(body_style(13.0, 600.0))
                        .color(t.text_primary),
                )
                .child(
                    text(format!("· {}", format_value(p.value)))
                        .font(TextStyle::new(13.0, 600.0).features("'tnum' 1"))
                        .color(t.text_primary),
                );
            if let Some(cmp) = p.comparison.filter(|v| v.is_finite()) {
                r = r.child(
                    text(format!("· {comparison_label}: {}", format_value(cmp)))
                        .font(TextStyle::new(12.0, 500.0).features("'tnum' 1"))
                        .color(t.text_secondary),
                );
            }
            r
        }
        None => row()
            .key(format!("{key}-readout"))
            .role("status")
            .live_region(LiveRegion::Polite)
            .w_full()
            .py(4.0)
            .child(
                text("Arahkan penunjuk atau fokus ke grafik untuk melihat nilai.")
                    .font(body_style(13.0, 400.0))
                    .color(t.text_muted),
            ),
    };

    let has_comparison = data.iter().any(|p| p.comparison.is_some());
    let mut container = col()
        .key(key)
        .w_full()
        .gap(10.0)
        .transition(enter_transition)
        .child(legend_row)
        .child(plot)
        .child(end_labels)
        .child(readout)
        .child(disclosure_toggle(
            &format!("{key}-table-toggle"),
            props.table_open,
            props.on_toggle_table,
            t,
        ));

    if props.table_open {
        let mut tbl = col()
            .key(format!("{key}-table"))
            .role("table")
            .label("Tabel data tren omzet")
            .w_full()
            .radius(6.0)
            .fill(t.bg_subtle)
            .border(1.0, t.border);

        let mut head = row()
            .role("row")
            .w_full()
            .px(12.0)
            .py(8.0)
            .gap(12.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
            .child(
                el().grow(1.0).min_w(0.0).child(
                    text("Periode")
                        .font(body_style(12.0, 600.0))
                        .color(t.text_primary),
                ),
            )
            .child(
                el().w(140.0).child(
                    text("Nilai")
                        .font(body_style(12.0, 600.0))
                        .color(t.text_primary),
                ),
            );
        if has_comparison {
            head = head.child(
                el().w(160.0).child(
                    text(comparison_label)
                        .font(body_style(12.0, 600.0))
                        .color(t.text_primary),
                ),
            );
        }
        tbl = tbl.child(head);

        for (idx, point) in data.iter().enumerate() {
            let mut r = row()
                .role("row")
                .w_full()
                .px(12.0)
                .py(7.0)
                .gap(12.0)
                .border_sides(
                    if idx + 1 < data.len() {
                        [0.0, 0.0, 1.0, 0.0]
                    } else {
                        [0.0; 4]
                    },
                    t.border,
                )
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        text(&point.label)
                            .font(body_style(13.0, 500.0))
                            .color(t.text_primary),
                    ),
                )
                .child(
                    el().w(140.0).child(
                        text(format_value(point.value))
                            .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
                            .color(t.text_secondary),
                    ),
                );
            if has_comparison {
                let cmp_str = point
                    .comparison
                    .filter(|v| v.is_finite())
                    .map(&format_value)
                    .unwrap_or_else(|| "–".to_string());
                r = r.child(
                    el().w(160.0).child(
                        text(cmp_str)
                            .font(TextStyle::new(13.0, 400.0).features("'tnum' 1"))
                            .color(t.text_muted),
                    ),
                );
            }
            tbl = tbl.child(r);
        }
        container = container.child(tbl);
    }

    container
}

/// Menyiapkan baris [`BarList`] terurut menurun dengan `"Lainnya"` selalu di posisi terakhir
/// (sesuai commit `4b66d15`).
pub fn prepare_bar_rows(rows: &[BarRow], max_items: usize) -> Vec<BarRow> {
    let cap = max_items.max(1);
    let mut sorted: Vec<BarRow> = rows
        .iter()
        .filter(|r| r.value.is_finite())
        .cloned()
        .collect();
    sorted.sort_by(|a, b| {
        (a.label == "Lainnya")
            .cmp(&(b.label == "Lainnya"))
            .then_with(|| b.value.partial_cmp(&a.value).unwrap_or(Ordering::Equal))
            .then_with(|| a.label.cmp(&b.label))
    });
    if sorted.len() <= cap {
        return sorted;
    }
    let keep = cap.saturating_sub(1);
    let rest = sorted.split_off(keep);
    let extra: f64 = rest.iter().map(|r| r.value).sum();
    if let Some(existing) = sorted.iter_mut().find(|r| r.label == "Lainnya") {
        existing.value += extra;
    } else {
        sorted.push(BarRow {
            label: "Lainnya".to_string(),
            value: extra,
        });
    }
    sorted.sort_by_key(|r| r.label == "Lainnya");
    sorted
}

pub struct BarListProps<'a> {
    pub key: &'a str,
    pub rows: &'a [BarRow],
    pub max_items: usize,
    pub aria_label: &'a str,
    pub table_open: bool,
    pub on_toggle_table: rune::TxHandler,
}

/// Daftar bar horizontal berlabel (`BarList`) dengan `"Lainnya"` di akhir dan tabel data opsional.
pub fn bar_list(
    props: BarListProps<'_>,
    format_value: impl Fn(f64) -> String,
    t: &ThemeTokens,
) -> El {
    let key = props.key;
    let aria_label = props.aria_label;
    let data = prepare_bar_rows(props.rows, props.max_items);
    if data.is_empty() {
        return text("Belum ada data.")
            .key(format!("{key}-empty"))
            .font(body_style(13.0, 400.0))
            .color(t.text_muted);
    }

    let max = data.iter().map(|r| r.value).fold(0.0_f64, f64::max);
    let bar_color = t.charts.series[0];

    let mut bars = col()
        .key(key)
        .role("list")
        .label(aria_label)
        .w_full()
        .gap(12.0);

    for (idx, item) in data.iter().enumerate() {
        let ratio = if max > 0.0 {
            (item.value.max(0.0) / max).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let formatted = format_value(item.value);
        let fill_bar = if ratio > 0.0 {
            Some(el().w_frac(ratio).h_full().radius(4.0).fill(bar_color))
        } else {
            None
        };

        bars = bars.child(
            col()
                .key(format!("{key}-row-{idx}"))
                .role("listitem")
                .label(format!("{}: {formatted}", item.label))
                .w_full()
                .gap(5.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(10.0)
                        .child(
                            text(&item.label)
                                .font(body_style(13.0, 500.0))
                                .color(t.text_primary)
                                .truncate(),
                        )
                        .child(
                            text(&formatted)
                                .font(TextStyle::new(13.0, 600.0).features("'tnum' 1"))
                                .color(t.text_primary)
                                .single_line(),
                        ),
                )
                .child(
                    el().w_full()
                        .h(8.0)
                        .radius(4.0)
                        .fill(t.bg_hover)
                        .children(fill_bar),
                ),
        );
    }

    let mut wrap = col()
        .w_full()
        .gap(12.0)
        .child(bars)
        .child(disclosure_toggle(
            &format!("{key}-table-toggle"),
            props.table_open,
            props.on_toggle_table,
            t,
        ));

    if props.table_open {
        let mut tbl = col()
            .key(format!("{key}-table"))
            .role("table")
            .label(format!("Tabel {aria_label}"))
            .w_full()
            .radius(6.0)
            .fill(t.bg_subtle)
            .border(1.0, t.border)
            .child(
                row()
                    .role("row")
                    .w_full()
                    .px(12.0)
                    .py(7.0)
                    .justify_between()
                    .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                    .child(
                        text("Label")
                            .font(body_style(12.0, 600.0))
                            .color(t.text_primary),
                    )
                    .child(
                        text("Nilai")
                            .font(body_style(12.0, 600.0))
                            .color(t.text_primary),
                    ),
            );
        for (idx, item) in data.iter().enumerate() {
            tbl = tbl.child(
                row()
                    .role("row")
                    .w_full()
                    .px(12.0)
                    .py(6.0)
                    .justify_between()
                    .border_sides(
                        if idx + 1 < data.len() {
                            [0.0, 0.0, 1.0, 0.0]
                        } else {
                            [0.0; 4]
                        },
                        t.border,
                    )
                    .child(
                        text(&item.label)
                            .font(body_style(13.0, 500.0))
                            .color(t.text_primary)
                            .truncate(),
                    )
                    .child(
                        text(format_value(item.value))
                            .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
                            .color(t.text_secondary)
                            .single_line(),
                    ),
            );
        }
        wrap = wrap.child(tbl);
    }

    wrap
}

/// Tombol disclosure `"Lihat tabel data"` / `"Sembunyikan tabel data"` yang dapat diakses keyboard.
pub fn disclosure_toggle(
    key: &str,
    open: bool,
    on_press: rune::TxHandler,
    t: &ThemeTokens,
) -> El {
    let label = if open {
        "Sembunyikan tabel data"
    } else {
        "Lihat tabel data"
    };
    row()
        .key(key)
        .role("button")
        .expanded(open)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .gap(6.0)
        .items_center()
        .min_h(30.0)
        .on_press(on_press)
        .child(
            text(label)
                .font(body_style(13.0, 500.0))
                .color(t.text_secondary),
        )
        .child(icon(&icons::CHEVRON_DOWN, 14.0).color(t.text_muted))
}

/// Tabel aksesibilitas untuk matriks heatmap 7 hari × 24 jam (opsi `"Lihat tabel data"`).
pub fn heatmap_data_table(
    key: &str,
    matrix: &[[f64; HEATMAP_HOURS]; HEATMAP_DAYS],
    t: &ThemeTokens,
) -> El {
    let mut tbl = col()
        .key(key)
        .role("table")
        .label("Tabel jam sibuk transaksi per hari dan jam")
        .w_full()
        .radius(6.0)
        .fill(t.bg_subtle)
        .border(1.0, t.border);

    let mut header = row()
        .role("row")
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            el().w(66.0).child(
                text("Hari")
                    .font(body_style(12.0, 600.0))
                    .color(t.text_primary),
            ),
        )
        .child(
            el().grow(1.0).min_w(0.0).child(
                text("Jam aktif (WIB)")
                    .font(body_style(12.0, 600.0))
                    .color(t.text_primary),
            ),
        )
        .child(
            el().w(72.0).child(
                text("Total")
                    .font(body_style(12.0, 600.0))
                    .color(t.text_primary),
            ),
        );
    let _ = &mut header;
    tbl = tbl.child(header);

    for (day, row_vals) in matrix.iter().enumerate() {
        let day_total: f64 = row_vals.iter().copied().filter(|v| v.is_finite()).sum();
        let active_hours: Vec<String> = row_vals
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0.0)
            .map(|(h, v)| format!("{h:02}.00 ({})", format_qty(Some(*v), 0)))
            .collect();
        let hours_summary = if active_hours.is_empty() {
            "Tidak ada transaksi".to_string()
        } else {
            active_hours.join(", ")
        };

        tbl = tbl.child(
            row()
                .role("row")
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .items_start()
                .border_sides(
                    if day + 1 < HEATMAP_DAYS {
                        [0.0, 0.0, 1.0, 0.0]
                    } else {
                        [0.0; 4]
                    },
                    t.border,
                )
                .child(
                    el().w(66.0).child(
                        text(WEEKDAY_LONG[day])
                            .font(body_style(12.0, 600.0))
                            .color(t.text_primary),
                    ),
                )
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        text(hours_summary)
                            .font(TextStyle::new(12.0, 400.0).features("'tnum' 1"))
                            .color(t.text_secondary)
                            .wrap(),
                    ),
                )
                .child(
                    el().w(72.0).child(
                        text(format!("{} trx", format_qty(Some(day_total), 0)))
                            .font(TextStyle::new(12.0, 600.0).features("'tnum' 1"))
                            .color(t.text_primary)
                            .single_line(),
                    ),
                ),
        );
    }

    tbl
}
