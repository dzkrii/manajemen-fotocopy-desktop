//! Demo interaktif & snapshot headless untuk komponen [`DonutChart`] dan [`Heatmap`].
//!
//! Jalankan interaktif:
//! `cargo run -p fotocopy-app --example charts_demo`
//!
//! Render snapshot headless:
//! `cargo run -p fotocopy-app --example charts_demo -- --scene terang --snap docs/rune-spike/fase2c/terang.png`

#![forbid(unsafe_code)]

use fotocopy_app::charts::{
    DonutChart, DonutRow, DonutState, HEATMAP_DAYS, HEATMAP_HOURS, Heatmap, HeatmapState,
};
use fotocopy_app::format::{format_qty, format_rupiah};
use fotocopy_app::theme::{ThemeId, ThemeTokens, theme_tokens};
use rune::{AppSpec, Cx, El, ScrollSpec, TextStyle, Tx, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DemoLayout {
    SideBySide,
    SingleTheme(ThemeId),
}

struct DemoState {
    layout: DemoLayout,
    empty_mode: bool,
    light_donut: DonutState,
    light_heatmap: HeatmapState,
    dark_donut: DonutState,
    dark_heatmap: HeatmapState,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            layout: DemoLayout::SideBySide,
            empty_mode: false,
            light_donut: DonutState::default(),
            light_heatmap: HeatmapState::default(),
            dark_donut: DonutState::default(),
            dark_heatmap: HeatmapState::default(),
        }
    }
}

fn sample_donut_rows() -> Vec<DonutRow> {
    vec![
        DonutRow::new("Fotocopy", 1_450_000.0),
        DonutRow::new("Print Warna", 980_000.0),
        DonutRow::new("Jilid Spiral", 420_000.0),
        DonutRow::new("Laminating", 310_000.0),
        DonutRow::new("Scan Dokumen", 195_000.0),
        DonutRow::new("ATK", 145_000.0),
        DonutRow::new("Materai & Map", 85_000.0),
    ]
}

fn sample_heatmap_matrix() -> [[f64; HEATMAP_HOURS]; HEATMAP_DAYS] {
    let mut m = [[0.0_f64; HEATMAP_HOURS]; HEATMAP_DAYS];
    let weekday_profile = [
        (7, 2.0),
        (8, 6.0),
        (9, 11.0),
        (10, 16.0),
        (11, 14.0),
        (12, 7.0),
        (13, 12.0),
        (14, 15.0),
        (15, 13.0),
        (16, 10.0),
        (17, 8.0),
        (18, 5.0),
        (19, 4.0),
        (20, 2.0),
    ];
    for (day, scale) in [(0usize, 1.0_f64), (1, 0.9), (2, 1.1), (3, 0.85), (4, 1.2)] {
        for &(hour, base) in &weekday_profile {
            m[day][hour] = (base * scale).round();
        }
    }
    for (hour, v) in [
        (8, 3.0),
        (9, 7.0),
        (10, 10.0),
        (11, 9.0),
        (12, 5.0),
        (13, 6.0),
        (14, 4.0),
        (15, 3.0),
    ] {
        m[5][hour] = v;
    }
    for (hour, v) in [(10, 2.0), (11, 4.0), (13, 3.0), (14, 2.0)] {
        m[6][hour] = v;
    }
    m
}

struct PanelConfig<'a> {
    panel_key: &'a str,
    title: &'a str,
    tokens: &'a ThemeTokens,
    rows: &'a [DonutRow],
    matrix: &'a [[f64; HEATMAP_HOURS]; HEATMAP_DAYS],
    donut_state: DonutState,
    heatmap_state: HeatmapState,
    is_light: bool,
}

fn themed_panel(cfg: PanelConfig<'_>) -> El {
    let PanelConfig {
        panel_key,
        title,
        tokens,
        rows,
        matrix,
        donut_state,
        heatmap_state,
        is_light,
    } = cfg;
    let donut_chart = if is_light {
        DonutChart::new(format!("{panel_key}-donut"), rows, donut_state, tokens)
            .label("Komposisi omzet per kategori")
            .format_value(|v| format_rupiah(Some(v)))
            .on_state(|s: &mut DemoState| &mut s.light_donut)
            .build()
    } else {
        DonutChart::new(format!("{panel_key}-donut"), rows, donut_state, tokens)
            .label("Komposisi omzet per kategori")
            .format_value(|v| format_rupiah(Some(v)))
            .on_state(|s: &mut DemoState| &mut s.dark_donut)
            .build()
    };

    let heatmap_chart = if is_light {
        Heatmap::new(format!("{panel_key}-heatmap"), matrix, heatmap_state, tokens)
            .label("Jam sibuk transaksi")
            .format_value(|v| format!("{} trx", format_qty(Some(v), 0)))
            .on_state(|s: &mut DemoState| &mut s.light_heatmap)
            .build()
    } else {
        Heatmap::new(format!("{panel_key}-heatmap"), matrix, heatmap_state, tokens)
            .label("Jam sibuk transaksi")
            .format_value(|v| format!("{} trx", format_qty(Some(v), 0)))
            .on_state(|s: &mut DemoState| &mut s.dark_heatmap)
            .build()
    };

    col()
        .key(panel_key)
        .w_full()
        .padding(20.0)
        .gap(16.0)
        .radius(12.0)
        .fill(tokens.bg_app)
        .border(1.0, tokens.border_strong)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    text(title)
                        .font(TextStyle::new(16.0, 700.0))
                        .color(tokens.text_primary),
                )
                .child(
                    el()
                        .px(8.0)
                        .py(3.0)
                        .radius(999.0)
                        .fill(tokens.accent_soft)
                        .border(1.0, tokens.accent_border)
                        .child(
                            text(if is_light { "Terang" } else { "Gelap" })
                                .font(TextStyle::new(11.5, 600.0))
                                .color(tokens.accent),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .padding(16.0)
                .gap(12.0)
                .radius(10.0)
                .fill(tokens.bg_surface)
                .border(1.0, tokens.border)
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("Komposisi Omzet Kategori")
                                .font(TextStyle::new(14.5, 700.0))
                                .color(tokens.text_primary),
                        )
                        .child(
                            text("Hover, fokus keyboard (Tab/panah), atau klik irisan & legenda; kategori berlebih digabung ke Lainnya")
                                .font(TextStyle::new(12.0, 400.0))
                                .color(tokens.text_secondary)
                                .wrap(),
                        ),
                )
                .child(donut_chart),
        )
        .child(
            col()
                .w_full()
                .padding(16.0)
                .gap(12.0)
                .radius(10.0)
                .fill(tokens.bg_surface)
                .border(1.0, tokens.border)
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("Jam Sibuk Transaksi (WIB)")
                                .font(TextStyle::new(14.5, 700.0))
                                .color(tokens.text_primary),
                        )
                        .child(
                            text("Matriks 7 hari × 24 jam dengan skala warna sekuensial 5 tingkat dan readout langsung")
                                .font(TextStyle::new(12.0, 400.0))
                                .color(tokens.text_secondary)
                                .wrap(),
                        ),
                )
                .child(heatmap_chart),
        )
}

fn view(s: &DemoState, _: &mut Cx<DemoState>) -> El {
    let light_tokens = theme_tokens(ThemeId::Terang);
    let dark_tokens = theme_tokens(ThemeId::Gelap);
    let light_kit = light_tokens.to_kit();

    let rows = if s.empty_mode {
        Vec::new()
    } else {
        sample_donut_rows()
    };
    let matrix = if s.empty_mode {
        [[0.0_f64; HEATMAP_HOURS]; HEATMAP_DAYS]
    } else {
        sample_heatmap_matrix()
    };

    match s.layout {
        DemoLayout::SingleTheme(theme_id) => {
            let is_light = theme_id == ThemeId::Terang;
            let tokens = if is_light {
                &light_tokens
            } else {
                &dark_tokens
            };
            let (d_state, h_state) = if is_light {
                (s.light_donut, s.light_heatmap)
            } else {
                (s.dark_donut, s.dark_heatmap)
            };
            let title = if s.empty_mode {
                "Demo Grafik Laporan: Keadaan Kosong"
            } else if d_state.pinned.is_some() || h_state.active_cell().is_some() {
                "Demo Grafik Laporan: Keadaan Terpilih"
            } else {
                "Demo Grafik Laporan: DonutChart & Heatmap"
            };
            col()
                .key("demo-single-root")
                .w_full()
                .h_full()
                .padding(20.0)
                .fill(tokens.bg_app)
                .child(themed_panel(PanelConfig {
                    panel_key: "single",
                    title,
                    tokens,
                    rows: &rows,
                    matrix: &matrix,
                    donut_state: d_state,
                    heatmap_state: h_state,
                    is_light,
                }))
        }
        DemoLayout::SideBySide => {
            let header = row()
                .w_full()
                .items_center()
                .gap(12.0)
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("Exemplar Komponen Grafik Fase 2C")
                                .font(TextStyle::new(20.0, 700.0))
                                .color(light_tokens.text_primary),
                        )
                        .child(
                            text("Perbandingan DonutChart dan Heatmap pada tema Terang dan Gelap")
                                .font(TextStyle::new(13.0, 400.0))
                                .color(light_tokens.text_secondary),
                        ),
                )
                .child(spacer())
                .child(
                    Button::new(if s.empty_mode {
                        "Tampilkan Data Contoh"
                    } else {
                        "Simulasi Keadaan Kosong"
                    })
                    .variant(ButtonVariant::Outline)
                    .on_press(|st: &mut DemoState, tx: &mut Tx| {
                        st.empty_mode = !st.empty_mode;
                        st.light_donut.clear();
                        st.light_heatmap.clear();
                        st.dark_donut.clear();
                        st.dark_heatmap.clear();
                        tx.instant();
                    })
                    .build(&light_kit),
                );

            col()
                .key("demo-root")
                .w_full()
                .h_full()
                .scroll(ScrollSpec::default())
                .padding(24.0)
                .gap(20.0)
                .fill(light_tokens.bg_subtle)
                .child(header)
                .child(themed_panel(PanelConfig {
                    panel_key: "light",
                    title: "Tema Terang",
                    tokens: &light_tokens,
                    rows: &rows,
                    matrix: &matrix,
                    donut_state: s.light_donut,
                    heatmap_state: s.light_heatmap,
                    is_light: true,
                }))
                .child(themed_panel(PanelConfig {
                    panel_key: "dark",
                    title: "Tema Gelap",
                    tokens: &dark_tokens,
                    rows: &rows,
                    matrix: &matrix,
                    donut_state: s.dark_donut,
                    heatmap_state: s.dark_heatmap,
                    is_light: false,
                }))
        }
    }
}

fn main() {
    rune::run(AppSpec {
        scenes: &[
            ("terang", |s: &mut DemoState| {
                s.layout = DemoLayout::SingleTheme(ThemeId::Terang);
                s.empty_mode = false;
            }),
            ("gelap", |s: &mut DemoState| {
                s.layout = DemoLayout::SingleTheme(ThemeId::Gelap);
                s.empty_mode = false;
            }),
            ("terpilih-terang", |s: &mut DemoState| {
                s.layout = DemoLayout::SingleTheme(ThemeId::Terang);
                s.empty_mode = false;
                s.light_donut = DonutState {
                    pinned: Some(1),
                    ..Default::default()
                };
                s.light_heatmap = HeatmapState {
                    hovered: Some((0, 10)),
                    focused: None,
                };
            }),
            ("terpilih-gelap", |s: &mut DemoState| {
                s.layout = DemoLayout::SingleTheme(ThemeId::Gelap);
                s.empty_mode = false;
                s.dark_donut = DonutState {
                    pinned: Some(1),
                    ..Default::default()
                };
                s.dark_heatmap = HeatmapState {
                    hovered: Some((0, 10)),
                    focused: None,
                };
            }),
            ("kosong-terang", |s: &mut DemoState| {
                s.layout = DemoLayout::SingleTheme(ThemeId::Terang);
                s.empty_mode = true;
            }),
            ("kosong-gelap", |s: &mut DemoState| {
                s.layout = DemoLayout::SingleTheme(ThemeId::Gelap);
                s.empty_mode = true;
            }),
            ("perbandingan", |s: &mut DemoState| {
                s.layout = DemoLayout::SideBySide;
                s.empty_mode = false;
            }),
        ],
        ..AppSpec::new("Demo Grafik Laporan", (960.0, 820.0), DemoState::default, view)
    });
}
