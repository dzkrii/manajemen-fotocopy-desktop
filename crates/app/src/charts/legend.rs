//! Komponen legenda bersama untuk grafik donat dan skala intensitas heatmap.

use std::rc::Rc;

use rune::{Color, Cursor, El, TextStyle, col, el, row, text};

use crate::format::format_qty;
use crate::theme::ThemeTokens;

use super::donut::{DonutSlice, DonutState};
use super::{dim_color, format_percent_id};

/// Penempel handler interaksi untuk tiap baris legenda donat (`index`, `total_slices`).
pub(crate) type LegendItemHook = Rc<dyn Fn(El, usize, usize) -> El>;

/// Membangun daftar legenda interaktif untuk [`DonutChart`](super::DonutChart) yang sinkron
/// dengan irisan donat (hover, fokus keyboard, navigasi panah, dan klik/Enter).
pub fn build_donut_legend(
    key: &str,
    chart_label: &str,
    slices: &[DonutSlice],
    state: DonutState,
    tokens: &ThemeTokens,
    format_value: &dyn Fn(f64) -> String,
    item_hook: Option<&LegendItemHook>,
) -> El {
    let len = slices.len();
    let active = state.active_index(len);

    let mut list = col()
        .key(format!("{key}-legend"))
        .role("list")
        .label(format!("Legenda {chart_label}"))
        .grow(1.0)
        // Cukup untuk nama, nominal jutaan, dan persen; bila tidak muat, legenda turun ke bawah cincin.
        .min_w(264.0)
        .gap(4.0);

    for (i, slice) in slices.iter().enumerate() {
        let is_active = active == Some(i);
        let is_pinned = state.pinned == Some(i);
        let is_dim = active.is_some() && !is_active;

        let val_text = format_value(slice.value);
        let pct_text = format_percent_id(slice.share_pct);
        let pct_spoken = format_qty(Some(slice.share_pct), 1);
        let a11y_label = format!("{}: {}, {} persen", slice.label, val_text, pct_spoken);

        let swatch_color = if is_dim {
            dim_color(slice.color, 0.4)
        } else {
            slice.color
        };
        let name_color = if is_dim {
            dim_color(tokens.text_primary, 0.55)
        } else {
            tokens.text_primary
        };
        let val_color = if is_dim {
            dim_color(tokens.text_primary, 0.55)
        } else {
            tokens.text_primary
        };
        let pct_color = if is_dim {
            dim_color(tokens.text_muted, 0.55)
        } else {
            tokens.text_secondary
        };
        let row_fill = if is_pinned {
            tokens.bg_active
        } else if is_active {
            tokens.bg_hover
        } else {
            Color::TRANSPARENT
        };
        let row_border = if is_pinned {
            tokens.accent_border
        } else {
            Color::TRANSPARENT
        };

        let mut item = row()
            .key(format!("{key}-legend-{i}"))
            .role("button")
            .checked(is_pinned)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, -2.0, tokens.focus_ring)
            .position_in_set(i + 1, len)
            .label(a11y_label)
            .cursor(Cursor::Pointer)
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(8.0)
            .items_center()
            .radius(6.0)
            .fill(row_fill)
            .border(1.0, row_border)
            .child(
                el()
                    .size(10.0, 10.0)
                    .radius(3.0)
                    .fill(swatch_color)
                    .a11y_hidden(),
            )
            .child(
                el()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        text(&slice.label)
                            .font(TextStyle::new(
                                13.0,
                                if is_active { 600.0 } else { 500.0 },
                            ))
                            .color(name_color)
                            .wrap(),
                    ),
            )
            .child(
                text(val_text)
                    .font(TextStyle::new(13.0, 600.0).features("'tnum' 1"))
                    .color(val_color)
                    .single_line(),
            )
            .child(
                row().min_w(44.0).justify_end().child(
                    text(pct_text)
                        .font(TextStyle::new(12.0, 500.0).features("'tnum' 1"))
                        .color(pct_color)
                        .single_line(),
                ),
            );

        if let Some(hook) = item_hook {
            item = hook(item, i, len);
        }

        list = list.child(item);
    }

    list
}

/// Membangun legenda skala intensitas 5 tingkat untuk [`Heatmap`](super::Heatmap).
pub fn build_heat_scale_legend(key: &str, tokens: &ThemeTokens) -> El {
    let mut scale = row()
        .key(format!("{key}-scale"))
        .role("group")
        .label("Skala intensitas")
        .items_center()
        .gap(4.0)
        .child(
            text("Lebih sedikit")
                .font(TextStyle::new(12.0, 400.0))
                .color(tokens.text_secondary),
        );

    for (level, color) in tokens.charts.heat.iter().enumerate() {
        scale = scale.child(
            el()
                .key(format!("{key}-scale-{level}"))
                .size(12.0, 12.0)
                .radius(2.5)
                .fill(*color)
                .border(0.5, tokens.border)
                .a11y_hidden(),
        );
    }

    scale.child(
        text("Lebih banyak")
            .font(TextStyle::new(12.0, 400.0))
            .color(tokens.text_secondary),
    )
}
