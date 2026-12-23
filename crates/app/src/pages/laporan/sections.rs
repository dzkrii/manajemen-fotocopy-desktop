//! Bagian-bagian tampilan halaman Laporan: kontrol periode, loading skeleton, tampilan
//! rentang tanggal, tampilan harian, dan tabel rincian dengan paginasi.

use chrono::NaiveDate;
use rune::{El, TextStyle, Tx, TxHandler, col, el, row, text};
use rune_kit::{
    Badge, BadgeVariant, Button, Callout, Checkbox, DateField, DateLabels, DateOrder, DateValue, Kit,
    SegmentedControl, Skeleton, Weekday,
};

use crate::charts::{DonutChart, DonutRow, Heatmap};
use crate::format::{
    format_date_long, format_date_short, format_qty, format_rupiah, today_local_iso,
};
use crate::pages::{body_style, page_header};
use crate::report_agg::{average_basket, delta, fill_days, moving_average};
use crate::theme::ThemeTokens;
use crate::widgets::{
    EmptyState, ErrorBannerVariant, Pager, PagerMetrics, secondary_button_skin,
};
use crate::{AppState, app_ctx, icons};

use super::charts_view::{
    BarListProps, BarRow, ChartCardProps, StatTileConfig, TrendChartProps, TrendPoint, bar_list,
    chart_card, disclosure_toggle, heatmap_data_table, mini_toggle, stat_tile, trend_chart,
};
use super::{
    DAILY_PAGE_SIZE, DonutMode, LOW_STOCK_PAGE_SIZE, LaporanState, RangePreset, ReportMode,
    SERVICE_PAGE_SIZE, ServiceMetric, TrendComparisonMode, apply_custom_range, apply_range_preset,
    build_category_bar_rows, build_category_donut_rows, build_payment_donut_rows,
    build_top_service_rows, daily_cancel_sparkline, format_tile_currency, load_daily_report,
    load_range_report, pick_daily_date, switch_mode,
};

/// Label bulan, hari, dan navigasi kalender berlokalisasi Bahasa Indonesia untuk `DateField`.
pub fn indonesian_date_labels() -> DateLabels {
    DateLabels::new()
        .months([
            "Januari",
            "Februari",
            "Maret",
            "April",
            "Mei",
            "Juni",
            "Juli",
            "Agustus",
            "September",
            "Oktober",
            "November",
            "Desember",
        ])
        .months_short([
            "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
        ])
        .weekdays_short(["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"])
        .weekdays_full([
            "Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu",
        ])
        .month_title_pattern("{month} {year}")
        .day_label_pattern("{weekday}, {day} {month} {year}")
        .prev_year("Tahun sebelumnya")
        .prev_month("Bulan sebelumnya")
        .next_month("Bulan berikutnya")
        .next_year("Tahun berikutnya")
        .calendar("Kalender")
        .choose_date("Pilih tanggal")
        .year("Tahun")
        .month("Bulan")
        .day("Tanggal")
        .empty("kosong")
        .year_placeholder("tttt")
        .month_placeholder("bb")
        .day_placeholder("hh")
}

pub fn naive_to_date_value(date: NaiveDate) -> Option<DateValue> {
    use chrono::Datelike;
    DateValue::new(date.year(), date.month() as u8, date.day() as u8)
}

pub fn ymd_to_date_value(ymd: &str) -> Option<DateValue> {
    crate::format::parse_local_ymd(ymd).and_then(naive_to_date_value)
}

pub fn date_value_to_ymd(dv: DateValue) -> String {
    format!("{:04}-{:02}-{:02}", dv.year(), dv.month(), dv.day())
}

fn two_col_grid(narrow: bool, left: El, right: El, left_grow: f32, right_grow: f32) -> El {
    if narrow {
        col().w_full().gap(16.0).child(left).child(right)
    } else {
        row()
            .w_full()
            .gap(16.0)
            .items_start()
            .child(col().grow(left_grow).min_w(0.0).child(left))
            .child(col().grow(right_grow).min_w(0.0).child(right))
    }
}

fn kpi_grid(narrow: bool, tiles: [El; 4]) -> El {
    let [t0, t1, t2, t3] = tiles;
    if narrow {
        col()
            .w_full()
            .gap(12.0)
            .child(row().w_full().gap(12.0).child(t0).child(t1))
            .child(row().w_full().gap(12.0).child(t2).child(t3))
    } else {
        row()
            .w_full()
            .gap(12.0)
            .items_stretch()
            .child(t0)
            .child(t1)
            .child(t2)
            .child(t3)
    }
}

fn card_surface(key: &str, t: &ThemeTokens) -> El {
    col()
        .key(key)
        .w_full()
        .padding(18.0)
        .gap(12.0)
        .radius(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
}

fn loading_dashboard(is_range: bool, narrow: bool, t: &ThemeTokens, k: &Kit) -> El {
    let skel_tile = |idx: usize| {
        col()
            .key(format!("laporan-skel-tile-{idx}"))
            .grow(1.0)
            .min_w(0.0)
            .padding(18.0)
            .gap(10.0)
            .radius(10.0)
            .fill(t.bg_surface)
            .border(1.0, t.border)
            .child(Skeleton::new().size(96.0, 14.0).build(k))
            .child(Skeleton::new().size(140.0, 26.0).build(k))
            .child(Skeleton::new().size(160.0, 12.0).build(k))
    };

    let skel_card = |idx: usize, body_h: f32| {
        col()
            .key(format!("laporan-skel-card-{idx}"))
            .w_full()
            .padding(20.0)
            .gap(14.0)
            .radius(10.0)
            .fill(t.bg_surface)
            .border(1.0, t.border)
            .child(Skeleton::new().size(180.0, 18.0).build(k))
            .child(Skeleton::new().height(body_h).build(k))
    };

    let status_msg = if is_range {
        "Memuat laporan rentang tanggal…"
    } else {
        "Memuat laporan harian…"
    };

    let mut root = col()
        .key("laporan-loading")
        .role("status")
        .label(status_msg)
        .w_full()
        .gap(16.0)
        .child(kpi_grid(
            narrow,
            [skel_tile(0), skel_tile(1), skel_tile(2), skel_tile(3)],
        ));

    if is_range {
        root = root.child(skel_card(10, 180.0));
    }

    root.child(two_col_grid(
        narrow,
        skel_card(20, 140.0),
        skel_card(21, 140.0),
        1.0,
        1.0,
    ))
    .child(
        row()
            .key("laporan-loading-status")
            .w_full()
            .padding(16.0)
            .center()
            .radius(10.0)
            .fill(t.bg_surface)
            .border(1.0, t.border)
            .child(
                text(status_msg)
                    .font(body_style(13.0, 500.0))
                    .color(t.text_muted),
            ),
    )
}

fn header_with_tabs(l: &LaporanState, narrow: bool, t: &ThemeTokens, k: &Kit) -> El {
    let subtitle = match l.mode {
        ReportMode::Range => {
            "Analisis omzet, tren harian, kategori layanan, dan jam sibuk dalam rentang tanggal."
        }
        ReportMode::Daily => {
            "Ringkasan omzet harian, metode pembayaran, layanan terlaris, dan stok menipis."
        }
    };
    let selected_idx = match l.mode {
        ReportMode::Range => 0,
        ReportMode::Daily => 1,
    };
    let tabs = SegmentedControl::new(&["Rentang tanggal", "Harian"], Some(selected_idx))
        .key("laporan-mode-tabs")
        .label("Mode laporan")
        .as_tabs()
        .fit()
        .segment_key(0, "laporan-tab-range")
        .segment_key(1, "laporan-tab-daily")
        .controls(0, "laporan-panel-range")
        .controls(1, "laporan-panel-daily")
        .on_pick(|s: &mut AppState, idx, tx| {
            let next = if idx == 0 {
                ReportMode::Range
            } else {
                ReportMode::Daily
            };
            switch_mode(s, next, tx);
        })
        .build(k);

    if narrow {
        col()
            .w_full()
            .gap(12.0)
            .child(page_header("Laporan", subtitle, t))
            .child(tabs)
    } else {
        row()
            .w_full()
            .justify_between()
            .items_start()
            .gap(16.0)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(page_header("Laporan", subtitle, t)),
            )
            .child(tabs)
    }
}

fn range_controls_bar(
    l: &LaporanState,
    narrow: bool,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let today_dv = naive_to_date_value(l.today());
    let labels = indonesian_date_labels();
    let preset_idx = match l.active_preset {
        RangePreset::Today => Some(0),
        RangePreset::SevenDays => Some(1),
        RangePreset::ThirtyDays => Some(2),
        RangePreset::ThisMonth => Some(3),
        RangePreset::LastMonth => Some(4),
        RangePreset::Custom => None,
    };

    let presets = SegmentedControl::new(
        &["Hari ini", "7 hari", "30 hari", "Bulan ini", "Bulan lalu"],
        preset_idx,
    )
    .key("laporan-range-presets")
    .label("Pilihan rentang cepat")
    .fit()
    .segment_key(0, "laporan-preset-today")
    .segment_key(1, "laporan-preset-7days")
    .segment_key(2, "laporan-preset-30days")
    .segment_key(3, "laporan-preset-this-month")
    .segment_key(4, "laporan-preset-last-month")
    .on_pick(|s: &mut AppState, idx, _tx| {
        let preset = match idx {
            0 => RangePreset::Today,
            1 => RangePreset::SevenDays,
            2 => RangePreset::ThirtyDays,
            3 => RangePreset::ThisMonth,
            _ => RangePreset::LastMonth,
        };
        apply_range_preset(s, preset);
    })
    .build(k);

    let mut from_builder = DateField::new(&l.from_field)
        .key("laporan-date-from")
        .label("Dari tanggal")
        .date_order(DateOrder::Dmy)
        .separator("/")
        .first_day_of_week(Weekday::Monday)
        .labels(labels.clone())
        .width(Some(148.0))
        .invalid(l.range_validation_error.is_some())
        .on_edit(|s: &mut AppState| &mut s.laporan.from_field)
        .on_change(|s: &mut AppState, val| {
            s.laporan.active_preset = RangePreset::Custom;
            s.laporan.date_from = val.map(date_value_to_ymd).unwrap_or_default();
        })
        .on_commit(|s: &mut AppState, val| {
            s.laporan.active_preset = RangePreset::Custom;
            if let Some(dv) = val {
                s.laporan.date_from = date_value_to_ymd(dv);
            }
            apply_custom_range(s);
        });
    if let Some(td) = today_dv {
        from_builder = from_builder.today(td);
    }
    let from_el = from_builder.build(k, overlays);

    let mut to_builder = DateField::new(&l.to_field)
        .key("laporan-date-to")
        .label("Sampai tanggal")
        .date_order(DateOrder::Dmy)
        .separator("/")
        .first_day_of_week(Weekday::Monday)
        .labels(labels)
        .width(Some(148.0))
        .invalid(l.range_validation_error.is_some())
        .on_edit(|s: &mut AppState| &mut s.laporan.to_field)
        .on_change(|s: &mut AppState, val| {
            s.laporan.active_preset = RangePreset::Custom;
            s.laporan.date_to = val.map(date_value_to_ymd).unwrap_or_default();
        })
        .on_commit(|s: &mut AppState, val| {
            s.laporan.active_preset = RangePreset::Custom;
            if let Some(dv) = val {
                s.laporan.date_to = date_value_to_ymd(dv);
            }
            apply_custom_range(s);
        });
    if let Some(td) = today_dv {
        to_builder = to_builder.today(td);
    }
    let to_el = to_builder.build(k, overlays);

    let apply_btn = Button::new("Terapkan")
        .skin(secondary_button_skin(t, k))
        .icon(&icons::REFRESH)
        .disabled(l.range_loading)
        .on_press(|s: &mut AppState| apply_custom_range(s))
        .build(k)
        .key("laporan-apply-range-btn");

    let custom_form = row()
        .flex_wrap()
        .gap(10.0)
        .items_center()
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    text("Dari")
                        .font(body_style(13.0, 500.0))
                        .color(t.text_secondary),
                )
                .child(from_el),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    text("Sampai")
                        .font(body_style(13.0, 500.0))
                        .color(t.text_secondary),
                )
                .child(to_el),
        )
        .child(apply_btn);

    let controls_layout = if narrow {
        col()
            .w_full()
            .gap(10.0)
            .child(presets)
            .child(custom_form)
    } else {
        row()
            .w_full()
            .flex_wrap()
            .justify_between()
            .items_center()
            .gap(12.0)
            .child(presets)
            .child(custom_form)
    };

    let mut bar = card_surface("laporan-range-controls", t)
        .role("region")
        .label("Filter rentang tanggal")
        .padding(14.0)
        .gap(10.0)
        .child(controls_layout);

    if let Some(msg) = &l.range_validation_error {
        bar = bar.child(
            text(msg)
                .key("laporan-range-validation-error")
                .role("alert")
                .font(body_style(13.0, 500.0))
                .color(t.danger)
                .wrap(),
        );
    }

    bar
}

fn daily_controls_bar(
    l: &LaporanState,
    narrow: bool,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let today = l.today();
    let today_iso = today_local_iso(Some(today));
    let yesterday_iso = crate::format::offset_local_iso_from(today, -1);
    let quick_idx = if l.selected_date == yesterday_iso {
        Some(0)
    } else if l.selected_date == today_iso {
        Some(1)
    } else {
        None
    };

    let quick = SegmentedControl::new(&["Kemarin", "Hari ini"], quick_idx)
        .key("laporan-daily-quick")
        .label("Pilihan tanggal cepat")
        .fit()
        .segment_key(0, "laporan-daily-yesterday")
        .segment_key(1, "laporan-daily-today")
        .on_pick(|s: &mut AppState, idx, _tx| {
            let base = s.laporan.today();
            let target = if idx == 0 {
                crate::format::offset_local_iso_from(base, -1)
            } else {
                today_local_iso(Some(base))
            };
            pick_daily_date(s, target);
        })
        .build(k);

    let mut date_builder = DateField::new(&l.daily_field)
        .key("laporan-daily-date")
        .label("Tanggal laporan")
        .date_order(DateOrder::Dmy)
        .separator("/")
        .first_day_of_week(Weekday::Monday)
        .labels(indonesian_date_labels())
        .width(Some(148.0))
        .on_edit(|s: &mut AppState| &mut s.laporan.daily_field)
        .on_change(|s: &mut AppState, val| {
            if let Some(dv) = val {
                s.laporan.selected_date = date_value_to_ymd(dv);
            }
        })
        .on_commit(|s: &mut AppState, val| {
            if let Some(dv) = val {
                let ymd = date_value_to_ymd(dv);
                pick_daily_date(s, ymd);
            }
        });
    if let Some(td) = naive_to_date_value(today) {
        date_builder = date_builder.today(td);
    }
    let date_el = date_builder.build(k, overlays);

    let reload_btn = Button::new("Muat ulang")
        .skin(secondary_button_skin(t, k))
        .icon(&icons::REFRESH)
        .disabled(l.daily_loading)
        .on_press(|s: &mut AppState| load_daily_report(s))
        .build(k)
        .key("laporan-daily-reload-btn");

    let date_row = row()
        .flex_wrap()
        .items_center()
        .gap(12.0)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    text("Tanggal")
                        .font(body_style(13.0, 500.0))
                        .color(t.text_secondary),
                )
                .child(date_el),
        )
        .child(reload_btn);

    let controls_layout = if narrow {
        col().w_full().gap(10.0).child(quick).child(date_row)
    } else {
        row()
            .w_full()
            .items_center()
            .gap(12.0)
            .child(quick)
            .child(date_row)
    };

    card_surface("laporan-daily-controls", t)
        .role("region")
        .label("Kontrol tanggal laporan harian")
        .padding(14.0)
        .child(controls_layout)
}

fn donut_card_table(key: &str, rows: &[DonutRow], t: &ThemeTokens) -> El {
    if rows.is_empty() {
        return text("Belum ada data.")
            .font(body_style(13.0, 400.0))
            .color(t.text_muted);
    }
    let total: f64 = rows.iter().map(|r| r.value).sum();
    let mut tbl = col()
        .key(key)
        .role("table")
        .label("Tabel komposisi omzet")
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
                .gap(12.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        text("Kategori")
                            .font(body_style(12.0, 600.0))
                            .color(t.text_primary),
                    ),
                )
                .child(
                    el().w(120.0).child(
                        text("Omzet")
                            .font(body_style(12.0, 600.0))
                            .color(t.text_primary),
                    ),
                )
                .child(
                    el().w(64.0).child(
                        text("Porsi")
                            .font(body_style(12.0, 600.0))
                            .color(t.text_primary),
                    ),
                ),
        );

    for (idx, r) in rows.iter().enumerate() {
        let pct = if total > 0.0 {
            r.value / total * 100.0
        } else {
            0.0
        };
        tbl = tbl.child(
            row()
                .role("row")
                .w_full()
                .px(12.0)
                .py(6.0)
                .gap(12.0)
                .border_sides(
                    if idx + 1 < rows.len() {
                        [0.0, 0.0, 1.0, 0.0]
                    } else {
                        [0.0; 4]
                    },
                    t.border,
                )
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        text(&r.label)
                            .font(body_style(13.0, 500.0))
                            .color(t.text_primary)
                            .truncate(),
                    ),
                )
                .child(
                    el().w(120.0).child(
                        text(format_rupiah(Some(r.value)))
                            .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
                            .color(t.text_secondary),
                    ),
                )
                .child(
                    el().w(64.0).child(
                        text(format!("{}%", format_qty(Some(pct), 1)))
                            .font(TextStyle::new(12.0, 500.0).features("'tnum' 1"))
                            .color(t.text_muted),
                    ),
                ),
        );
    }
    tbl
}

fn transfer_metric_box(
    key: &str,
    label: &str,
    value: &str,
    note: &str,
    note_color: rune::Color,
    t: &ThemeTokens,
) -> El {
    col()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .padding(14.0)
        .gap(4.0)
        .radius(6.0)
        .fill(t.bg_subtle)
        .border(1.0, t.border)
        .child(
            text(label)
                .font(body_style(13.0, 500.0))
                .color(t.text_secondary)
                .wrap(),
        )
        .child(
            text(value)
                .key(format!("{key}-value"))
                .font(TextStyle::new(20.0, 700.0).features("'tnum' 1"))
                .color(t.text_primary)
                .wrap(),
        )
        .child(
            text(note)
                .key(format!("{key}-note"))
                .font(body_style(12.0, 400.0))
                .color(note_color)
                .wrap(),
        )
}

fn transfer_summary_card(
    transfer_count: i64,
    transfer_fee_total: i64,
    transfer_volume: i64,
    narrow: bool,
    t: &ThemeTokens,
    k: &Kit,
) -> Option<El> {
    if transfer_count <= 0 && transfer_volume <= 0 && transfer_fee_total <= 0 {
        return None;
    }

    let count_val = format_qty(Some(transfer_count as f64), 0);
    let fee_val = format_tile_currency(transfer_fee_total as f64);
    let volume_val = format_tile_currency(transfer_volume as f64);

    let count_box = transfer_metric_box(
        "laporan-transfer-count",
        "Jumlah transaksi transfer",
        &count_val,
        "Entri transfer selesai",
        t.text_secondary,
        t,
    );
    let fee_box = transfer_metric_box(
        "laporan-transfer-fee",
        "Total admin (pendapatan)",
        &fee_val,
        "Masuk ke pendapatan toko",
        t.success,
        t,
    );
    let volume_box = transfer_metric_box(
        "laporan-transfer-volume",
        "Volume nominal",
        &volume_val,
        "Informasi, tidak dihitung sebagai pendapatan",
        t.text_muted,
        t,
    );

    let metrics_grid = if narrow {
        col()
            .w_full()
            .gap(10.0)
            .child(count_box)
            .child(fee_box)
            .child(volume_box)
    } else {
        row()
            .w_full()
            .gap(12.0)
            .items_stretch()
            .child(count_box)
            .child(fee_box)
            .child(volume_box)
    };

    Some(
        card_surface("laporan-transfer-card", t)
            .role("region")
            .label("Layanan Transfer")
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_start()
                    .gap(12.0)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text("Layanan transfer")
                                    .font(body_style(16.0, 700.0))
                                    .color(t.text_primary),
                            )
                            .child(
                                text("Ringkasan layanan transfer; hanya biaya admin yang dihitung sebagai pendapatan.")
                                    .font(body_style(13.0, 400.0))
                                    .color(t.text_secondary)
                                    .wrap(),
                            ),
                    )
                    .child(
                        Badge::new(format!("{count_val} transfer"))
                            .colors(t.accent_soft, t.accent, Some(t.accent_border))
                            .non_live()
                            .build(k)
                            .key("laporan-transfer-badge"),
                    ),
            )
            .child(metrics_grid),
    )
}

/// Omzet dikurangi modal barang yang terjual.
fn profit_card(
    revenue: i64,
    cost: i64,
    incomplete: i64,
    narrow: bool,
    t: &ThemeTokens,
    k: &Kit,
) -> Option<El> {
    if revenue == 0 && cost == 0 {
        return None;
    }
    let profit = revenue - cost;
    let revenue_box = transfer_metric_box(
        "laporan-laba-omzet",
        "Omzet",
        &format_rupiah(Some(revenue as f64)),
        "Total penjualan",
        t.text_secondary,
        t,
    );
    let cost_box = transfer_metric_box(
        "laporan-laba-modal",
        "Modal barang terjual",
        &format_rupiah(Some(cost as f64)),
        "Dari harga beli stok yang terpakai",
        t.text_secondary,
        t,
    );
    let profit_box = transfer_metric_box(
        "laporan-laba-kotor",
        "Laba kotor",
        &format_rupiah(Some(profit as f64)),
        "Omzet dikurangi modal",
        if profit < 0 { t.danger } else { t.success },
        t,
    );
    let boxes = if narrow {
        col().w_full().gap(10.0)
    } else {
        row().w_full().gap(12.0).items_stretch()
    }
    .child(revenue_box)
    .child(cost_box)
    .child(profit_box);

    let mut card = card_surface("laporan-laba-card", t)
        .role("region")
        .label("Laba kotor")
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    text("Laba kotor")
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(
                    text("Belum dikurangi listrik, gaji, sewa, dan bahan yang tidak dicatat di Stok.")
                        .font(body_style(13.0, 400.0))
                        .color(t.text_secondary)
                        .wrap(),
                ),
        )
        .child(boxes);
    if incomplete > 0 {
        card = card.child(
            Callout::warning()
                .title("Laba sebenarnya lebih kecil dari ini")
                .description(format!(
                    "Modal bahan pada {incomplete} transaksi belum diisi di halaman Stok."
                ))
                .trailing(
                    Button::new("Lengkapi modal")
                        .skin(secondary_button_skin(t, k))
                        .on_press(|s: &mut AppState, tx: &mut Tx| {
                            s.stok.filter = 3;
                            s.stok.page = 1;
                            crate::pages::navigate_to(s, crate::pages::NavPage::Stok, tx);
                        })
                        .build(k)
                        .key("laporan-laba-lengkapi"),
                )
                .build(k)
                .key("laporan-laba-belum-lengkap"),
        );
    }
    Some(card)
}

fn donut_section_card(
    l: &LaporanState,
    has_transfers: bool,
    payment_rows: Vec<DonutRow>,
    category_rows: Vec<DonutRow>,
    reduced_motion: bool,
    t: &ThemeTokens,
    k: &Kit,
) -> El {
    let (title, subtitle, rows) = match l.donut_mode {
        DonutMode::PaymentMethod => (
            "Metode pembayaran",
            if has_transfers {
                "Porsi total pembayaran menurut cara bayar (termasuk nominal transfer)"
            } else {
                "Porsi omzet menurut cara bayar"
            },
            payment_rows,
        ),
        DonutMode::Category => (
            "Komposisi kategori",
            "Porsi omzet per kategori layanan",
            category_rows,
        ),
    };

    let mode_toggle = mini_toggle(
        "laporan-donut-mode",
        "Sumber data donat",
        [
            (
                "Cara bayar",
                l.donut_mode == DonutMode::PaymentMethod,
                TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.donut_mode = DonutMode::PaymentMethod;
                    s.laporan.donut_state.clear();
                    tx.instant();
                }),
            ),
            (
                "Kategori",
                l.donut_mode == DonutMode::Category,
                TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.donut_mode = DonutMode::Category;
                    s.laporan.donut_state.clear();
                    tx.instant();
                }),
            ),
        ],
        t,
    );

    let body = if l.donut_table_open {
        donut_card_table("laporan-donut-table", &rows, t)
    } else {
        DonutChart::new("laporan-donut", &rows, l.donut_state, t)
            .label(title)
            .format_value(|v| format_rupiah(Some(v)))
            .reduced_motion(reduced_motion)
            .on_state(|s: &mut AppState| &mut s.laporan.donut_state)
            .build()
    };

    chart_card(
        ChartCardProps {
            key: "laporan-donut-card",
            title,
            subtitle,
            actions: Some(mode_toggle),
            table_toggle: Some((
                l.donut_table_open,
                TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.donut_table_open = !s.laporan.donut_table_open;
                    tx.instant();
                }),
            )),
            body,
        },
        t,
        k,
    )
}

struct ServicesTableProps<'a> {
    key: &'a str,
    by_service: &'a [fotocopy_core::reports::ServiceTotal],
    page: usize,
    empty_title: &'a str,
    empty_desc: &'a str,
}

fn services_table_section(
    props: ServicesTableProps<'_>,
    on_page: impl Fn(&mut AppState, usize, &mut Tx) + 'static,
    t: &ThemeTokens,
    k: &Kit,
) -> El {
    let key = props.key;
    let by_service = props.by_service;
    let mut section = col().key(key).w_full().gap(12.0).child(
        text("Rincian per layanan")
            .font(body_style(16.0, 700.0))
            .color(t.text_primary),
    );

    if by_service.is_empty() {
        return section.child(
            EmptyState::new(props.empty_title)
                .key(format!("{key}-empty"))
                .description(props.empty_desc)
                .build(t),
        );
    }

    let metrics = PagerMetrics::compute(props.page, by_service.len(), SERVICE_PAGE_SIZE);
    let visible = metrics.slice(by_service);

    let mut tbl = col()
        .key(format!("{key}-table"))
        .role("table")
        .label("Rincian penjualan per layanan")
        .w_full()
        .radius(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
        .child(
            row()
                .role("row")
                .w_full()
                .px(14.0)
                .py(10.0)
                .gap(12.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        text("Layanan")
                            .font(body_style(13.0, 600.0))
                            .color(t.text_primary),
                    ),
                )
                .child(
                    el().w(110.0).child(
                        text("Qty terjual")
                            .font(body_style(13.0, 600.0))
                            .color(t.text_primary),
                    ),
                )
                .child(
                    el().w(150.0).child(
                        text("Total omzet")
                            .font(body_style(13.0, 600.0))
                            .color(t.text_primary),
                    ),
                ),
        );

    for (idx, srv) in visible.iter().enumerate() {
        tbl = tbl.child(
            row()
                .role("row")
                .w_full()
                .px(14.0)
                .py(9.0)
                .gap(12.0)
                .border_sides(
                    if idx + 1 < visible.len() {
                        [0.0, 0.0, 1.0, 0.0]
                    } else {
                        [0.0; 4]
                    },
                    t.border,
                )
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        if srv.service_id.starts_with("transfer:") {
                            row()
                                .w_full()
                                .gap(8.0)
                                .items_center()
                                .child(
                                    text(&srv.name)
                                        .font(body_style(13.0, 500.0))
                                        .color(t.text_primary)
                                        .truncate(),
                                )
                                .child(
                                    Badge::new("Transfer")
                                        .colors(t.accent_soft, t.accent, Some(t.accent_border))
                                        .non_live()
                                        .build(k),
                                )
                        } else {
                            text(&srv.name)
                                .font(body_style(13.0, 500.0))
                                .color(t.text_primary)
                                .truncate()
                        },
                    ),
                )
                .child(
                    el().w(110.0).child(
                        text(format_qty(Some(srv.qty as f64), 0))
                            .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
                            .color(t.text_secondary),
                    ),
                )
                .child(
                    el().w(150.0).child(
                        text(format_rupiah(Some(srv.total as f64)))
                            .font(TextStyle::new(13.0, 600.0).features("'tnum' 1"))
                            .color(t.text_primary),
                    ),
                ),
        );
    }

    section = section.child(tbl);
    if let Some(pager) = Pager::new(
        format!("{key}-pager"),
        metrics.page,
        by_service.len(),
        SERVICE_PAGE_SIZE,
        "layanan",
    )
    .on_page(on_page)
    .build(t, k)
    {
        section = section.child(pager);
    }
    section
}

fn range_panel(
    l: &LaporanState,
    narrow: bool,
    reduced_motion: bool,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let mut panel = col()
        .key("laporan-panel-range")
        .role("tabpanel")
        .w_full()
        .gap(18.0)
        .child(range_controls_bar(l, narrow, t, k, overlays));

    if let Some(err) = &l.range_error {
        return panel.child(
            app_ctx::error_banner("laporan-error", "Gagal memuat laporan", err)
                .variant(ErrorBannerVariant::Empty)
                .on_retry(|s: &mut AppState| load_range_report(s))
                .build(t, k),
        );
    }

    if l.range_loading {
        return panel.child(loading_dashboard(true, narrow, t, k));
    }

    let Some(report) = &l.range_report else {
        return panel.child(
            EmptyState::new("Laporan belum dimuat")
                .key("laporan-range-idle")
                .description("Pilih rentang tanggal di atas lalu tekan Terapkan.")
                .build(t),
        );
    };

    let filled_days = fill_days(&report.by_day, &report.date_from, &report.date_to);
    let filled_prev_days = l
        .prev_range_report
        .as_ref()
        .map(|prev| fill_days(&prev.by_day, &prev.date_from, &prev.date_to))
        .unwrap_or_default();

    let basket = average_basket(report.revenue as f64, report.transaction_count as f64);
    let prev_basket = l
        .prev_range_report
        .as_ref()
        .map(|p| average_basket(p.revenue as f64, p.transaction_count as f64))
        .unwrap_or(0.0);

    let cancel = crate::report_agg::cancel_stats(&l.range_txs);
    let prev_cancel = crate::report_agg::cancel_stats(&l.prev_range_txs);

    let rev_delta = l
        .prev_range_report
        .as_ref()
        .and_then(|p| delta(report.revenue as f64, p.revenue as f64).pct);
    let tx_delta = l
        .prev_range_report
        .as_ref()
        .and_then(|p| delta(report.transaction_count as f64, p.transaction_count as f64).pct);
    let basket_delta = l
        .prev_range_report
        .as_ref()
        .and_then(|_| delta(basket, prev_basket).pct);
    let cancel_delta = if l.range_tx_loaded {
        delta(cancel.rate, prev_cancel.rate).pct
    } else {
        None
    };

    let active_days_count = filled_days.iter().filter(|d| d.count > 0).count();
    let avg_per_day = average_basket(report.revenue as f64, filled_days.len() as f64);

    let banner = col()
        .key("laporan-range-banner")
        .w_full()
        .child(
            text(format!(
                "Menampilkan laporan {} sampai {} ({} hari • {} hari ada transaksi • rata-rata {}/hari).",
                format_date_short(&report.date_from),
                format_date_short(&report.date_to),
                format_qty(Some(filled_days.len() as f64), 0),
                format_qty(Some(active_days_count as f64), 0),
                format_rupiah(Some(avg_per_day.round())),
            ))
            .font(body_style(13.0, 500.0))
            .color(t.text_secondary)
            .wrap(),
        );
    panel = panel.child(banner);

    if let Some(tx_err) = &l.range_tx_error {
        panel = panel.child(
            crate::widgets::ErrorBanner::new(format!(
                "Sebagian data transaksi gagal dimuat untuk jam sibuk & pembatalan: {tx_err}"
            ))
            .key("laporan-range-tx-error")
            .on_retry(|s: &mut AppState| load_range_report(s))
            .build(t, k),
        );
    }

    let rev_spark: Vec<f64> = if filled_days.len() > 1 {
        filled_days.iter().map(|d| d.total as f64).collect()
    } else {
        Vec::new()
    };
    let tx_spark: Vec<f64> = if filled_days.len() > 1 {
        filled_days.iter().map(|d| d.count as f64).collect()
    } else {
        Vec::new()
    };
    let basket_spark: Vec<f64> = if filled_days.len() > 1 {
        filled_days
            .iter()
            .map(|d| average_basket(d.total as f64, d.count as f64).round())
            .collect()
    } else {
        Vec::new()
    };
    let cancel_spark = if l.range_tx_loaded {
        daily_cancel_sparkline(&filled_days, &l.range_txs)
    } else {
        Vec::new()
    };

    let rev_val = format_tile_currency(report.revenue as f64);
    let tx_val = format_qty(Some(report.transaction_count as f64), 0);
    let basket_val = format_tile_currency(basket.round());
    let cancel_val = if l.range_tx_loaded {
        format!("{}%", format_qty(Some(cancel.rate * 100.0), 1))
    } else {
        "-".to_string()
    };
    let cancel_summary = l.range_tx_loaded.then(|| {
        format!(
            "{} batal dari {} transaksi",
            format_qty(Some(cancel.cancelled as f64), 0),
            format_qty(Some(cancel.total as f64), 0)
        )
    });

    // Baris 1: 4 StatTile
    panel = panel.child(kpi_grid(
        narrow,
        [
            stat_tile(
                StatTileConfig {
                    key: "laporan-kpi-revenue",
                    tile_index: 0,
                    label: "Total omzet",
                    value: &rev_val,
                    delta: rev_delta,
                    delta_label: "dibanding periode lalu",
                    sub_summary: None,
                    sparkline: &rev_spark,
                    invert: false,
                    table_open: l.stat_sparkline_open[0],
                },
                t,
                k,
            ),
            stat_tile(
                StatTileConfig {
                    key: "laporan-kpi-tx",
                    tile_index: 1,
                    label: "Transaksi selesai",
                    value: &tx_val,
                    delta: tx_delta,
                    delta_label: "dibanding periode lalu",
                    sub_summary: None,
                    sparkline: &tx_spark,
                    invert: false,
                    table_open: l.stat_sparkline_open[1],
                },
                t,
                k,
            ),
            stat_tile(
                StatTileConfig {
                    key: "laporan-kpi-basket",
                    tile_index: 2,
                    label: "Rata-rata per transaksi",
                    value: &basket_val,
                    delta: basket_delta,
                    delta_label: "dibanding periode lalu",
                    sub_summary: None,
                    sparkline: &basket_spark,
                    invert: false,
                    table_open: l.stat_sparkline_open[2],
                },
                t,
                k,
            ),
            stat_tile(
                StatTileConfig {
                    key: "laporan-kpi-cancel",
                    tile_index: 3,
                    label: "Tingkat pembatalan",
                    value: &cancel_val,
                    delta: cancel_delta,
                    delta_label: "dibanding periode lalu",
                    sub_summary: cancel_summary.as_deref(),
                    sparkline: &cancel_spark,
                    invert: true,
                    table_open: l.stat_sparkline_open[3],
                },
                t,
                k,
            ),
        ],
    ));

    if let Some(card) = profit_card(
        report.revenue,
        report.cost,
        report.cost_incomplete,
        narrow,
        t,
        k,
    ) {
        panel = panel.child(card);
    }

    if let Some(transfer_card) = transfer_summary_card(
        report.transfer_count,
        report.transfer_fee_total,
        report.transfer_volume,
        narrow,
        t,
        k,
    ) {
        panel = panel.child(transfer_card);
    }

    // Baris 2: TrendChart omzet
    let can_ma7 = filled_days.len() >= 14;
    let effective_trend_mode = if can_ma7 {
        l.trend_comparison_mode
    } else {
        TrendComparisonMode::Previous
    };
    let day_totals: Vec<f64> = filled_days.iter().map(|d| d.total as f64).collect();
    let ma7 = moving_average(&day_totals, 7.0);
    let trend_points: Vec<TrendPoint> = filled_days
        .iter()
        .enumerate()
        .map(|(idx, d)| TrendPoint {
            label: format_date_short(&d.date),
            value: d.total as f64,
            comparison: match effective_trend_mode {
                TrendComparisonMode::Ma7 => ma7.get(idx).copied().flatten(),
                TrendComparisonMode::Previous => {
                    filled_prev_days.get(idx).map(|p| p.total as f64)
                }
            },
        })
        .collect();

    let trend_cmp_label = match effective_trend_mode {
        TrendComparisonMode::Ma7 => "Rata-rata 7 hari".to_string(),
        TrendComparisonMode::Previous => match &l.prev_range_report {
            Some(prev) => format!(
                "Periode lalu ({} – {})",
                format_date_short(&prev.date_from),
                format_date_short(&prev.date_to)
            ),
            None => "Periode sebelumnya".to_string(),
        },
    };

    let trend_actions = can_ma7.then(|| {
        mini_toggle(
            "laporan-trend-mode",
            "Garis pembanding tren",
            [
                (
                    "Periode lalu",
                    effective_trend_mode == TrendComparisonMode::Previous,
                    TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                        s.laporan.trend_comparison_mode = TrendComparisonMode::Previous;
                        tx.instant();
                    }),
                ),
                (
                    "Rata-rata 7 hari",
                    effective_trend_mode == TrendComparisonMode::Ma7,
                    TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                        s.laporan.trend_comparison_mode = TrendComparisonMode::Ma7;
                        tx.instant();
                    }),
                ),
            ],
            t,
        )
    });

    let prev_tx_count = l
        .prev_range_report
        .as_ref()
        .map(|p| p.transaction_count)
        .unwrap_or(0);
    let trend_body = if report.transaction_count == 0 && prev_tx_count == 0 {
        text("Belum ada omzet pada periode ini maupun periode pembanding.")
            .key("laporan-trend-empty")
            .font(body_style(13.0, 400.0))
            .color(t.text_muted)
    } else {
        trend_chart(
            TrendChartProps {
                key: "laporan-trend",
                points: &trend_points,
                comparison_label: &trend_cmp_label,
                reduced_motion,
                hovered: l.trend_hovered,
                focused: l.trend_focused,
                table_open: l.trend_table_open,
                on_toggle_table: TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.trend_table_open = !s.laporan.trend_table_open;
                    tx.instant();
                }),
            },
            |v| format_rupiah(Some(v)),
            t,
        )
    };

    let trend_subtitle = format!(
        "Omzet harian {} sampai {}",
        format_date_short(&report.date_from),
        format_date_short(&report.date_to)
    );
    panel = panel.child(chart_card(
        ChartCardProps {
            key: "laporan-trend-card",
            title: "Tren omzet harian",
            subtitle: &trend_subtitle,
            actions: trend_actions,
            table_toggle: None,
            body: trend_body,
        },
        t,
        k,
    ));

    // Baris 3: Donut metode pembayaran / kategori + BarList layanan teratas
    let payment_donut = build_payment_donut_rows(&report.by_payment_method);
    let category_donut = build_category_donut_rows(&report.by_service, &l.services);
    let donut_card = donut_section_card(
        l,
        report.transfer_count > 0,
        payment_donut,
        category_donut,
        reduced_motion,
        t,
        k,
    );

    let top_services = build_top_service_rows(&report.by_service, l.range_service_metric);
    let top_services_metric = l.range_service_metric;
    let top_services_actions = mini_toggle(
        "laporan-range-service-metric",
        "Metrik layanan rentang tanggal",
        [
            (
                "Omzet",
                top_services_metric == ServiceMetric::Total,
                TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.range_service_metric = ServiceMetric::Total;
                    tx.instant();
                }),
            ),
            (
                "Qty",
                top_services_metric == ServiceMetric::Qty,
                TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.range_service_metric = ServiceMetric::Qty;
                    tx.instant();
                }),
            ),
        ],
        t,
    );
    let top_services_body = bar_list(
        BarListProps {
            key: "laporan-top-services",
            rows: &top_services,
            max_items: 6,
            aria_label: "Layanan teratas",
            table_open: l.top_services_table_open,
            on_toggle_table: TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                s.laporan.top_services_table_open = !s.laporan.top_services_table_open;
                tx.instant();
            }),
        },
        move |v| match top_services_metric {
            ServiceMetric::Qty => format_qty(Some(v), 0),
            ServiceMetric::Total => format_rupiah(Some(v)),
        },
        t,
    );
    let top_services_card = chart_card(
        ChartCardProps {
            key: "laporan-top-services-card",
            title: "Layanan teratas",
            subtitle: match top_services_metric {
                ServiceMetric::Qty => "Peringkat menurut jumlah terjual",
                ServiceMetric::Total => "Peringkat menurut total omzet",
            },
            actions: Some(top_services_actions),
            table_toggle: None,
            body: top_services_body,
        },
        t,
        k,
    );

    panel = panel.child(two_col_grid(narrow, donut_card, top_services_card, 1.0, 1.0));

    // Baris 4: BarList kategori + Heatmap jam sibuk
    let category_bars: Vec<BarRow> = build_category_bar_rows(&report.by_service, &l.services);
    let category_body = if let Some(srv_err) = &l.services_error {
        text(format!(
            "Gagal memuat daftar layanan untuk pengelompokan kategori: {srv_err}"
        ))
        .role("alert")
        .font(body_style(13.0, 400.0))
        .color(t.danger)
        .wrap()
    } else {
        bar_list(
            BarListProps {
                key: "laporan-category-bars",
                rows: &category_bars,
                max_items: 7,
                aria_label: "Omzet per kategori layanan",
                table_open: l.category_table_open,
                on_toggle_table: TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.category_table_open = !s.laporan.category_table_open;
                    tx.instant();
                }),
            },
            |v| format_rupiah(Some(v)),
            t,
        )
    };
    let category_card = chart_card(
        ChartCardProps {
            key: "laporan-category-card",
            title: "Omzet per kategori",
            subtitle: "Distribusi pendapatan menurut kategori layanan",
            actions: None,
            table_toggle: None,
            body: category_body,
        },
        t,
        k,
    );

    let matrix_usize = crate::report_agg::hour_weekday_matrix(&l.range_txs);
    let mut matrix_f64 = [[0.0_f64; 24]; 7];
    let mut heatmap_total_count = 0usize;
    for (d, r) in matrix_usize.iter().enumerate() {
        for (h, &v) in r.iter().enumerate() {
            matrix_f64[d][h] = v as f64;
            heatmap_total_count += v;
        }
    }

    let heatmap_body = if let Some(tx_err) = &l.range_tx_error {
        text(format!(
            "Gagal memuat riwayat transaksi untuk jam sibuk: {tx_err}"
        ))
        .role("alert")
        .font(body_style(13.0, 400.0))
        .color(t.danger)
        .wrap()
    } else if heatmap_total_count == 0 {
        Heatmap::new("laporan-heatmap", &matrix_f64, l.heatmap_state, t)
            .label("Jam sibuk transaksi per hari dan jam")
            .reduced_motion(reduced_motion)
            .build()
    } else {
        let mut hm_col = col()
            .w_full()
            .gap(12.0)
            .child(
                Heatmap::new("laporan-heatmap", &matrix_f64, l.heatmap_state, t)
                    .label("Jam sibuk transaksi per hari dan jam")
                    .format_value(|v| format!("{} trx", format_qty(Some(v), 0)))
                    .reduced_motion(reduced_motion)
                    .on_state(|s: &mut AppState| &mut s.laporan.heatmap_state)
                    .build(),
            )
            .child(disclosure_toggle(
                "laporan-heatmap-table-toggle",
                l.heatmap_table_open,
                TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.heatmap_table_open = !s.laporan.heatmap_table_open;
                    tx.instant();
                }),
                t,
            ));
        if l.heatmap_table_open {
            hm_col = hm_col.child(heatmap_data_table("laporan-heatmap-table", &matrix_f64, t));
        }
        hm_col
    };

    let heatmap_card = chart_card(
        ChartCardProps {
            key: "laporan-heatmap-card",
            title: "Jam sibuk transaksi",
            subtitle: "Jumlah transaksi selesai menurut hari dan jam (WIB)",
            actions: None,
            table_toggle: None,
            body: heatmap_body,
        },
        t,
        k,
    );

    // Beri proporsi lebar 1 : 1.55 pada desktop agar 24 sel jam heatmap muat lega tanpa terpotong.
    panel = panel.child(two_col_grid(narrow, category_card, heatmap_card, 1.0, 1.55));

    // Tabel Rincian per hari
    let visible_daily_rows: Vec<&fotocopy_core::reports::DayTotal> = if l.hide_empty_days {
        filled_days.iter().filter(|d| d.count > 0).collect()
    } else {
        filled_days.iter().collect()
    };

    let hide_empty_cb = Checkbox::new(l.hide_empty_days)
        .label("Sembunyikan hari kosong")
        .on_toggle_tx(|s: &mut AppState, tx: &mut Tx| {
            s.laporan.hide_empty_days = !s.laporan.hide_empty_days;
            s.laporan.daily_rows_page = 1;
            tx.instant();
        })
        .build(k)
        .key("laporan-hide-empty-days");

    let mut daily_rows_section = col()
        .key("laporan-daily-rows-section")
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap(12.0)
                .child(
                    text(format!(
                        "Rincian per hari ({})",
                        format_qty(Some(visible_daily_rows.len() as f64), 0)
                    ))
                    .font(body_style(16.0, 700.0))
                    .color(t.text_primary),
                )
                .child(hide_empty_cb),
        );

    if visible_daily_rows.is_empty() {
        daily_rows_section = daily_rows_section.child(
            card_surface("laporan-daily-rows-empty", t).child(
                text("Tidak ada hari dengan transaksi pada rentang ini.")
                    .font(body_style(13.0, 400.0))
                    .color(t.text_muted),
            ),
        );
    } else {
        let m = PagerMetrics::compute(l.daily_rows_page, visible_daily_rows.len(), DAILY_PAGE_SIZE);
        let page_slice = m.slice(&visible_daily_rows);
        let mut tbl = col()
            .key("laporan-daily-rows-table")
            .role("table")
            .label("Rincian omzet per hari")
            .w_full()
            .radius(10.0)
            .fill(t.bg_surface)
            .border(1.0, t.border)
            .child(
                row()
                    .role("row")
                    .w_full()
                    .px(14.0)
                    .py(10.0)
                    .gap(12.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                    .child(
                        el().grow(1.0).min_w(0.0).child(
                            text("Tanggal")
                                .font(body_style(13.0, 600.0))
                                .color(t.text_primary),
                        ),
                    )
                    .child(
                        el().w(110.0).child(
                            text("Transaksi")
                                .font(body_style(13.0, 600.0))
                                .color(t.text_primary),
                        ),
                    )
                    .child(
                        el().w(130.0).child(
                            text("Omzet")
                                .font(body_style(13.0, 600.0))
                                .color(t.text_primary),
                        ),
                    )
                    .child(
                        el().w(130.0).child(
                            text("Laba kotor")
                                .font(body_style(13.0, 600.0))
                                .color(t.text_primary),
                        ),
                    ),
            );

        for (idx, d) in page_slice.iter().enumerate() {
            let zero = d.count == 0;
            tbl = tbl.child(
                row()
                    .role("row")
                    .w_full()
                    .px(14.0)
                    .py(9.0)
                    .gap(12.0)
                    .border_sides(
                        if idx + 1 < page_slice.len() {
                            [0.0, 0.0, 1.0, 0.0]
                        } else {
                            [0.0; 4]
                        },
                        t.border,
                    )
                    .child(
                        el().grow(1.0).min_w(0.0).child(
                            text(format_date_short(&d.date))
                                .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
                                .color(if zero { t.text_muted } else { t.text_primary }),
                        ),
                    )
                    .child(
                        el().w(110.0).child(
                            text(format_qty(Some(d.count as f64), 0))
                                .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
                                .color(if zero { t.text_muted } else { t.text_secondary }),
                        ),
                    )
                    .child(
                        el().w(130.0).child(
                            text(format_rupiah(Some(d.total as f64)))
                                .font(TextStyle::new(13.0, 600.0).features("'tnum' 1"))
                                .color(if d.total == 0 {
                                    t.text_muted
                                } else {
                                    t.text_primary
                                }),
                        ),
                    )
                    .child(
                        el().w(130.0).child(
                            text(format_rupiah(Some((d.total - d.cost) as f64)))
                                .font(TextStyle::new(13.0, 600.0).features("'tnum' 1"))
                                .color(if d.total == d.cost {
                                    t.text_muted
                                } else if d.total < d.cost {
                                    t.danger
                                } else {
                                    t.text_primary
                                }),
                        ),
                    ),
            );
        }
        daily_rows_section = daily_rows_section.child(tbl);
        if let Some(pager) = Pager::new(
            "laporan-daily-rows-pager",
            m.page,
            visible_daily_rows.len(),
            DAILY_PAGE_SIZE,
            "hari",
        )
        .on_page(|s: &mut AppState, page, _| s.laporan.daily_rows_page = page)
        .build(t, k)
        {
            daily_rows_section = daily_rows_section.child(pager);
        }
    }

    panel = panel.child(daily_rows_section);

    // Tabel Rincian per layanan
    panel = panel.child(services_table_section(
        ServicesTableProps {
            key: "laporan-range-services-section",
            by_service: &report.by_service,
            page: l.range_service_page,
            empty_title: "Belum ada penjualan layanan pada rentang tanggal ini",
            empty_desc: "Transaksi yang selesai dalam rentang terpilih akan dirangkum di tabel ini.",
        },
        |s: &mut AppState, page, _| s.laporan.range_service_page = page,
        t,
        k,
    ));

    panel
}

fn daily_panel(
    l: &LaporanState,
    narrow: bool,
    reduced_motion: bool,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let mut panel = col()
        .key("laporan-panel-daily")
        .role("tabpanel")
        .w_full()
        .gap(18.0)
        .child(daily_controls_bar(l, narrow, t, k, overlays));

    if let Some(err) = &l.daily_error {
        return panel.child(
            app_ctx::error_banner("laporan-error", "Gagal memuat laporan harian", err)
                .variant(ErrorBannerVariant::Empty)
                .on_retry(|s: &mut AppState| load_daily_report(s))
                .build(t, k),
        );
    }

    if l.daily_loading {
        return panel.child(loading_dashboard(false, narrow, t, k));
    }

    let Some(report) = &l.daily_report else {
        return panel.child(
            EmptyState::new("Laporan harian belum dimuat")
                .key("laporan-daily-idle")
                .description("Pilih tanggal di atas untuk memuat ringkasan harian.")
                .build(t),
        );
    };

    let basket = average_basket(report.revenue as f64, report.transaction_count as f64);
    let prev_basket = l
        .prev_daily_report
        .as_ref()
        .map(|p| average_basket(p.revenue as f64, p.transaction_count as f64))
        .unwrap_or(0.0);

    let cancel = crate::report_agg::cancel_stats(&l.daily_txs);
    let prev_cancel = crate::report_agg::cancel_stats(&l.prev_daily_txs);

    let rev_delta = l
        .prev_daily_report
        .as_ref()
        .and_then(|p| delta(report.revenue as f64, p.revenue as f64).pct);
    let tx_delta = l
        .prev_daily_report
        .as_ref()
        .and_then(|p| delta(report.transaction_count as f64, p.transaction_count as f64).pct);
    let basket_delta = l
        .prev_daily_report
        .as_ref()
        .and_then(|_| delta(basket, prev_basket).pct);
    let cancel_delta = if l.daily_aux_loaded {
        delta(cancel.rate, prev_cancel.rate).pct
    } else {
        None
    };

    panel = panel.child(
        text(format!(
            "Menampilkan laporan untuk {} (transaksi batal tidak dihitung pada omzet).",
            format_date_long(&report.date),
        ))
        .key("laporan-daily-banner")
        .font(body_style(13.0, 500.0))
        .color(t.text_secondary)
        .wrap(),
    );

    if let Some(aux_err) = &l.daily_aux_error {
        panel = panel.child(
            crate::widgets::ErrorBanner::new(format!(
                "Sebagian data pembatalan gagal dimuat: {aux_err}"
            ))
            .key("laporan-daily-aux-error")
            .on_retry(|s: &mut AppState| load_daily_report(s))
            .build(t, k),
        );
    }

    let rev_val = format_tile_currency(report.revenue as f64);
    let tx_val = format_qty(Some(report.transaction_count as f64), 0);
    let basket_val = format_tile_currency(basket.round());
    let cancel_val = if l.daily_aux_loaded {
        format!("{}%", format_qty(Some(cancel.rate * 100.0), 1))
    } else {
        "-".to_string()
    };
    let cancel_summary = l.daily_aux_loaded.then(|| {
        format!(
            "{} batal dari {} transaksi",
            format_qty(Some(cancel.cancelled as f64), 0),
            format_qty(Some(cancel.total as f64), 0)
        )
    });

    // Baris 1: 4 StatTile
    panel = panel.child(kpi_grid(
        narrow,
        [
            stat_tile(
                StatTileConfig {
                    key: "laporan-kpi-revenue",
                    tile_index: 0,
                    label: "Total omzet",
                    value: &rev_val,
                    delta: rev_delta,
                    delta_label: "dibanding hari sebelumnya",
                    sub_summary: None,
                    sparkline: &[],
                    invert: false,
                    table_open: false,
                },
                t,
                k,
            ),
            stat_tile(
                StatTileConfig {
                    key: "laporan-kpi-tx",
                    tile_index: 1,
                    label: "Transaksi selesai",
                    value: &tx_val,
                    delta: tx_delta,
                    delta_label: "dibanding hari sebelumnya",
                    sub_summary: None,
                    sparkline: &[],
                    invert: false,
                    table_open: false,
                },
                t,
                k,
            ),
            stat_tile(
                StatTileConfig {
                    key: "laporan-kpi-basket",
                    tile_index: 2,
                    label: "Rata-rata per transaksi",
                    value: &basket_val,
                    delta: basket_delta,
                    delta_label: "dibanding hari sebelumnya",
                    sub_summary: None,
                    sparkline: &[],
                    invert: false,
                    table_open: false,
                },
                t,
                k,
            ),
            stat_tile(
                StatTileConfig {
                    key: "laporan-kpi-cancel",
                    tile_index: 3,
                    label: "Tingkat pembatalan",
                    value: &cancel_val,
                    delta: cancel_delta,
                    delta_label: "dibanding hari sebelumnya",
                    sub_summary: cancel_summary.as_deref(),
                    sparkline: &[],
                    invert: true,
                    table_open: false,
                },
                t,
                k,
            ),
        ],
    ));

    if let Some(card) = profit_card(
        report.revenue,
        report.cost,
        report.cost_incomplete,
        narrow,
        t,
        k,
    ) {
        panel = panel.child(card);
    }

    if let Some(transfer_card) = transfer_summary_card(
        report.transfer_count,
        report.transfer_fee_total,
        report.transfer_volume,
        narrow,
        t,
        k,
    ) {
        panel = panel.child(transfer_card);
    }

    // Baris 2: Donut + Stok menipis saat ini
    let payment_donut = build_payment_donut_rows(&report.by_payment_method);
    let category_donut = build_category_donut_rows(&report.by_service, &l.services);
    let donut_card = donut_section_card(
        l,
        report.transfer_count > 0,
        payment_donut,
        category_donut,
        reduced_motion,
        t,
        k,
    );

    let low_stock_btn = Button::new("Kelola stok")
        .skin(secondary_button_skin(t, k))
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            crate::pages::navigate_to(s, crate::pages::NavPage::Stok, tx);
        })
        .build(k)
        .key("laporan-manage-stock-btn");

    let mut low_stock_card = card_surface("laporan-low-stock-card", t).child(
        row()
            .w_full()
            .justify_between()
            .items_center()
            .gap(12.0)
            .child(
                row()
                    .gap(8.0)
                    .items_center()
                    .child(
                        text("Stok menipis saat ini")
                            .font(body_style(16.0, 700.0))
                            .color(t.text_primary),
                    )
                    .children((!report.low_stock.is_empty()).then(|| {
                        Badge::new(format!(
                            "{} item",
                            format_qty(Some(report.low_stock.len() as f64), 0)
                        ))
                        .variant(BadgeVariant::Warning)
                        .build(k)
                    })),
            )
            .child(low_stock_btn),
    );

    if report.low_stock.is_empty() {
        low_stock_card = low_stock_card.child(
            text("Semua stok bahan berada di atas batas minimum.")
                .font(body_style(13.0, 500.0))
                .color(t.success),
        );
    } else {
        let m = PagerMetrics::compute(l.low_stock_page, report.low_stock.len(), LOW_STOCK_PAGE_SIZE);
        let visible = m.slice(&report.low_stock);
        let mut list = col().w_full();
        for (idx, stk) in visible.iter().enumerate() {
            list = list.child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .py(8.0)
                    .gap(8.0)
                    .border_sides(
                        if idx + 1 < visible.len() {
                            [0.0, 0.0, 1.0, 0.0]
                        } else {
                            [0.0; 4]
                        },
                        t.border,
                    )
                    .child(
                        text(&stk.name)
                            .font(body_style(13.0, 500.0))
                            .color(t.text_primary)
                            .truncate(),
                    )
                    .child(
                        Badge::new(format!(
                            "Sisa {} / min {} {}",
                            format_qty(Some(stk.qty), 1),
                            format_qty(Some(stk.min_qty), 1),
                            stk.unit
                        ))
                        .variant(BadgeVariant::Warning)
                        .build(k),
                    ),
            );
        }
        low_stock_card = low_stock_card.child(list);
        if let Some(pager) = Pager::new(
            "laporan-low-stock-pager",
            m.page,
            report.low_stock.len(),
            LOW_STOCK_PAGE_SIZE,
            "stok menipis",
        )
        .on_page(|s: &mut AppState, page, _| s.laporan.low_stock_page = page)
        .build(t, k)
        {
            low_stock_card = low_stock_card.child(pager);
        }
    }

    panel = panel.child(two_col_grid(narrow, donut_card, low_stock_card, 1.0, 1.0));

    // Baris 3: Layanan teratas + Omzet per kategori
    let daily_metric = l.daily_service_metric;
    let daily_top_services = build_top_service_rows(&report.by_service, daily_metric);
    let daily_top_actions = mini_toggle(
        "laporan-daily-service-metric",
        "Metrik layanan harian",
        [
            (
                "Omzet",
                daily_metric == ServiceMetric::Total,
                TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.daily_service_metric = ServiceMetric::Total;
                    tx.instant();
                }),
            ),
            (
                "Qty",
                daily_metric == ServiceMetric::Qty,
                TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.daily_service_metric = ServiceMetric::Qty;
                    tx.instant();
                }),
            ),
        ],
        t,
    );
    let daily_top_card = chart_card(
        ChartCardProps {
            key: "laporan-daily-top-services-card",
            title: "Layanan teratas",
            subtitle: match daily_metric {
                ServiceMetric::Qty => "Peringkat menurut jumlah terjual",
                ServiceMetric::Total => "Peringkat menurut total omzet",
            },
            actions: Some(daily_top_actions),
            table_toggle: None,
            body: bar_list(
                BarListProps {
                    key: "laporan-daily-top-services",
                    rows: &daily_top_services,
                    max_items: 6,
                    aria_label: "Layanan teratas harian",
                    table_open: l.top_services_table_open,
                    on_toggle_table: TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                        s.laporan.top_services_table_open = !s.laporan.top_services_table_open;
                        tx.instant();
                    }),
                },
                move |v| match daily_metric {
                    ServiceMetric::Qty => format_qty(Some(v), 0),
                    ServiceMetric::Total => format_rupiah(Some(v)),
                },
                t,
            ),
        },
        t,
        k,
    );

    let daily_cats: Vec<BarRow> = build_category_bar_rows(&report.by_service, &l.services);
    let daily_cat_body = if let Some(srv_err) = &l.services_error {
        text(format!(
            "Gagal memuat daftar layanan untuk pengelompokan kategori: {srv_err}"
        ))
        .role("alert")
        .font(body_style(13.0, 400.0))
        .color(t.danger)
        .wrap()
    } else {
        bar_list(
            BarListProps {
                key: "laporan-daily-category-bars",
                rows: &daily_cats,
                max_items: 7,
                aria_label: "Omzet harian per kategori",
                table_open: l.category_table_open,
                on_toggle_table: TxHandler::new(|s: &mut AppState, tx: &mut Tx| {
                    s.laporan.category_table_open = !s.laporan.category_table_open;
                    tx.instant();
                }),
            },
            |v| format_rupiah(Some(v)),
            t,
        )
    };
    let daily_cat_card = chart_card(
        ChartCardProps {
            key: "laporan-daily-category-card",
            title: "Omzet per kategori",
            subtitle: "Pendapatan harian per kategori layanan",
            actions: None,
            table_toggle: None,
            body: daily_cat_body,
        },
        t,
        k,
    );

    panel = panel.child(two_col_grid(narrow, daily_top_card, daily_cat_card, 1.0, 1.0));

    // Tabel Rincian per layanan
    panel = panel.child(services_table_section(
        ServicesTableProps {
            key: "laporan-daily-services-section",
            by_service: &report.by_service,
            page: l.daily_service_page,
            empty_title: "Belum ada penjualan layanan pada tanggal ini",
            empty_desc: "Transaksi yang selesai pada tanggal terpilih akan dirangkum di tabel ini.",
        },
        |s: &mut AppState, page, _| s.laporan.daily_service_page = page,
        t,
        k,
    ));

    panel
}

/// Merakit seluruh pohon elemen halaman Laporan.
pub fn render_page(
    s: &AppState,
    window_w: f32,
    reduced_motion: bool,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let l = &s.laporan;
    let narrow = window_w < 960.0;

    let body = match l.mode {
        ReportMode::Range => range_panel(l, narrow, reduced_motion, t, k, overlays),
        ReportMode::Daily => daily_panel(l, narrow, reduced_motion, t, k, overlays),
    };

    col()
        .key("page-laporan")
        .w_full()
        .gap(20.0)
        .child(header_with_tabs(l, narrow, t, k))
        .child(body)
}
