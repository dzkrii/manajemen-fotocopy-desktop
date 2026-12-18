//! Tampilan halaman Riwayat transaksi: filter tanggal/status, ringkasan, tabel berpaginasi,
//! modal rincian transaksi, dan dialog konfirmasi pembatalan.

use std::borrow::Cow;
use std::hash::{Hash, Hasher};

use fotocopy_core::transactions::Transaction;
use rune::{Align, Cx, El, TextStyle, col, el, row, text};
use rune_kit::{
    Badge, BadgeVariant, Button, Callout, DateField, DateOrder, Field, Kit, SegmentedControl,
    Select, SelectAppearance, SelectOption, Table, TableColumn, TableStyle, Weekday,
};

use super::{
    PAGE_SIZE, QuickRange, SummaryMetrics, apply_quick_range, close_detail, confirm_void,
    date_value_to_ymd, has_transfer, indonesian_date_labels, load_transactions,
    on_date_filter_changed, on_status_filter_changed, open_detail, payment_method_label_str,
    quick_range_hint, range_summary_value, request_void, reset_all_filters,
    split_note_and_void_reason, status_label_str, today_date_value, transaction_revenue,
    transfer_kind_label,
};
use crate::format::{format_date_time, format_qty, format_rupiah_i64};
use crate::pages::{body_style, info_row, page_header, section_card, summary_tile};
use crate::theme::ThemeTokens;
use crate::widgets::{
    ConfirmDialog, EmptyState, ErrorBannerVariant, Modal, Pager, PagerMetrics,
    danger_button_skin, secondary_button_skin,
};
use crate::{AppState, app_ctx, icons};

const TABLE_HEADER_HEIGHT: f32 = 36.0;
const TABLE_ROW_HEIGHT: f32 = 40.0;
const TABLE_TALL_ROW_HEIGHT: f32 = 52.0;

fn row_height_for(trx: &Transaction, narrow: bool) -> f32 {
    if narrow || transaction_revenue(trx) != trx.total {
        TABLE_TALL_ROW_HEIGHT
    } else {
        TABLE_ROW_HEIGHT
    }
}

fn transfer_badge(t: &ThemeTokens, k: &Kit) -> El {
    Badge::new("Transfer")
        .colors(t.accent_soft, t.accent, Some(t.accent_border))
        .non_live()
        .build(k)
}

fn status_badge(status: &str, k: &Kit) -> El {
    let variant = if status == "batal" {
        BadgeVariant::Danger
    } else {
        BadgeVariant::Success
    };
    Badge::new(status_label_str(status))
        .variant(variant)
        .non_live()
        .build(k)
}

fn loading_box(key: &str, message: &str, t: &ThemeTokens) -> El {
    el()
        .key(key)
        .role("status")
        .w_full()
        .padding(24.0)
        .center()
        .radius(8.0)
        .fill(t.bg_subtle)
        .border(1.0, t.border)
        .child(
            text(message)
                .font(body_style(13.5, 500.0))
                .color(t.text_muted),
        )
}

fn filter_card(
    s: &AppState,
    narrow: bool,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let r = &s.riwayat;
    let today = today_date_value();
    let labels = indonesian_date_labels();

    let date_from_el = Field::new()
        .label("Dari tanggal")
        .control(
            DateField::new(&r.date_from)
                .key("riwayat-date-from")
                .label("Dari tanggal")
                .date_order(DateOrder::Dmy)
                .separator("/")
                .first_day_of_week(Weekday::Monday)
                .today(today)
                .allow_empty(true)
                .width(None)
                .labels(labels.clone())
                .invalid(r.range_error.is_some())
                .disabled(r.loading)
                .on_edit(|s: &mut AppState| &mut s.riwayat.date_from)
                .on_change(|s: &mut AppState, _| on_date_filter_changed(s))
                .build(k, overlays),
        )
        .build(k);

    let date_to_el = Field::new()
        .label("Sampai tanggal")
        .control(
            DateField::new(&r.date_to)
                .key("riwayat-date-to")
                .label("Sampai tanggal")
                .date_order(DateOrder::Dmy)
                .separator("/")
                .first_day_of_week(Weekday::Monday)
                .today(today)
                .allow_empty(true)
                .width(None)
                .labels(labels)
                .invalid(r.range_error.is_some())
                .disabled(r.loading)
                .on_edit(|s: &mut AppState| &mut s.riwayat.date_to)
                .on_change(|s: &mut AppState, _| on_date_filter_changed(s))
                .build(k, overlays),
        )
        .build(k);

    let status_options = [
        SelectOption::new("all", "Semua status"),
        SelectOption::new("selesai", "Selesai"),
        SelectOption::new("batal", "Batal"),
    ];
    let status_el = Field::new()
        .label("Status")
        .control(
            Select::options("riwayat-status-select", status_options)
                .label("Filter status transaksi")
                .appearance(SelectAppearance::Field)
                .fill()
                .current(Some(r.status.id()))
                .open_state(&r.status_select, |s: &mut AppState| &mut s.riwayat.status_select)
                .disabled(r.loading)
                .on_choose(|s: &mut AppState, id, _| on_status_filter_changed(s, id))
                .build(k, overlays),
        )
        .build(k);

    let quick_selected = match r.active_quick_range() {
        QuickRange::Today => Some(0),
        QuickRange::SevenDays => Some(1),
        QuickRange::All => Some(2),
        QuickRange::Custom => None,
    };
    let quick_control = col()
        .gap(8.0)
        .child(
            text("Rentang cepat")
                .font(TextStyle {
                    line_height: k.text_size(16.0),
                    ..k.ty.ui_medium
                })
                .color(k.c.text_base),
        )
        .child(
            SegmentedControl::new(&["Hari ini", "7 hari", "Semua"], quick_selected)
                .key("riwayat-quick-range")
                .segment_key(0, "riwayat-range-today")
                .segment_key(1, "riwayat-range-7days")
                .segment_key(2, "riwayat-range-all")
                .label("Pilihan rentang cepat")
                .fit()
                .on_pick(|s: &mut AppState, idx, _| {
                    let preset = match idx {
                        0 => QuickRange::Today,
                        1 => QuickRange::SevenDays,
                        _ => QuickRange::All,
                    };
                    apply_quick_range(s, preset);
                })
                .build(k),
        );

    let mut card = section_card(t, k).key("riwayat-filter-card");
    if narrow {
        card = card
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .items_end()
                    .child(col().grow(1.0).min_w(0.0).child(date_from_el))
                    .child(col().grow(1.0).min_w(0.0).child(date_to_el)),
            )
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .items_end()
                    .child(col().grow(1.0).min_w(0.0).child(status_el))
                    .child(quick_control),
            );
    } else {
        card = card.child(
            row()
                .w_full()
                .gap(12.0)
                .items_end()
                .child(col().grow(1.0).min_w(0.0).child(date_from_el))
                .child(col().grow(1.0).min_w(0.0).child(date_to_el))
                .child(col().grow(1.0).min_w(0.0).child(status_el))
                .child(quick_control),
        );
    }

    if let Some(err) = &r.range_error {
        card = card.child(
            text(err)
                .key("riwayat-range-error")
                .role("alert")
                .font(body_style(12.5, 500.0))
                .color(t.danger)
                .wrap(),
        );
    }

    card
}

fn summary_cards(s: &AppState, narrow: bool, t: &ThemeTokens) -> El {
    let r = &s.riwayat;
    let metrics = SummaryMetrics::compute(&r.transactions);
    let range_text = range_summary_value(r.date_from.value(), r.date_to.value());
    let range_hint = quick_range_hint(r.active_quick_range());

    let count_hint = if r.loading && !r.loaded_once {
        "Memuat data lokal…".to_string()
    } else if metrics.void_count > 0 {
        format!("{} selesai • {} batal", metrics.completed_count, metrics.void_count)
    } else {
        format!("{} selesai", metrics.completed_count)
    };

    let revenue_hint = if metrics.transfer_tx_count > 0 {
        "Transaksi selesai • di luar nominal transfer"
    } else {
        "Hanya transaksi selesai"
    };

    let t1 = summary_tile("Rentang tanggal", &range_text, range_hint, t);
    let t2 = summary_tile(
        "Total transaksi",
        &format!("{} transaksi", metrics.total_count),
        &count_hint,
        t,
    );
    let t3 = summary_tile(
        "Omzet periode",
        &format_rupiah_i64(metrics.revenue),
        revenue_hint,
        t,
    );

    if narrow {
        col()
            .key("riwayat-summary-row")
            .w_full()
            .gap(12.0)
            .child(t1)
            .child(t2)
            .child(t3)
    } else {
        row()
            .key("riwayat-summary-row")
            .w_full()
            .gap(12.0)
            .child(t1)
            .child(t2)
            .child(t3)
    }
}

fn customer_display(trx: &Transaction) -> &str {
    trx.customer_name
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("Pelanggan umum")
}

fn transactions_card(s: &AppState, narrow: bool, t: &ThemeTokens, k: &Kit) -> El {
    let r = &s.riwayat;

    let mut header_trailing = row().gap(8.0).items_center();
    if r.loading && r.loaded_once {
        header_trailing = header_trailing.child(
            text("Memuat…")
                .key("riwayat-reloading-status")
                .role("status")
                .font(body_style(12.5, 500.0))
                .color(t.text_muted),
        );
    }
    header_trailing = header_trailing.child(
        Badge::new(format!("{} transaksi", r.transactions.len()))
            .variant(BadgeVariant::Neutral)
            .non_live()
            .build(k),
    );

    let mut card = section_card(t, k)
        .key("riwayat-list-card")
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap(12.0)
                .child(
                    text("Daftar Transaksi")
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(header_trailing),
        );

    if let Some(err) = &r.load_error {
        return card.child(
            app_ctx::error_banner("riwayat-error", "Gagal memuat riwayat transaksi", err)
                .variant(ErrorBannerVariant::Empty)
                .on_retry(|s: &mut AppState| load_transactions(s))
                .build(t, k),
        );
    }

    if r.loading && r.transactions.is_empty() {
        return card.child(loading_box(
            "riwayat-loading",
            "Memuat riwayat transaksi…",
            t,
        ));
    }

    if r.transactions.is_empty() {
        let reset_btn = Button::new("Tampilkan semua transaksi")
            .skin(secondary_button_skin(t, k))
            .on_press(|s: &mut AppState| reset_all_filters(s))
            .build(k)
            .key("riwayat-empty-reset-btn");

        return card.child(
            EmptyState::new("Belum ada transaksi")
                .key("riwayat-empty")
                .description(
                    "Tidak ada transaksi yang sesuai dengan rentang tanggal atau filter status ini.",
                )
                .action(reset_btn)
                .build(t),
        );
    }

    let metrics = PagerMetrics::compute(r.page, r.transactions.len(), PAGE_SIZE);
    let visible_slice = metrics.slice(&r.transactions);
    let offset = metrics.range().start;
    let rows_height: f32 = visible_slice
        .iter()
        .map(|trx| row_height_for(trx, narrow))
        .sum();
    let table_height = TABLE_HEADER_HEIGHT + rows_height + 2.0;

    let mut heights_hasher = std::collections::hash_map::DefaultHasher::new();
    narrow.hash(&mut heights_hasher);
    r.page.hash(&mut heights_hasher);
    visible_slice.len().hash(&mut heights_hasher);
    for trx in visible_slice {
        trx.id.hash(&mut heights_hasher);
        trx.total.hash(&mut heights_hasher);
        trx.pass_through.hash(&mut heights_hasher);
    }
    let heights_version = heights_hasher.finish();

    let style = TableStyle {
        header_height: TABLE_HEADER_HEIGHT,
        row_height: TABLE_ROW_HEIGHT,
        ..TableStyle::from_kit(k)
    };
    let mono_font = style.mono;
    let cell_font = style.font;
    let theme_copy = *t;

    let kit = k.clone();
    let mut table_builder = Table::new(
        |s: &AppState| &s.riwayat.table,
        |s: &mut AppState| &mut s.riwayat.table,
        move |s: &AppState| {
            let m = PagerMetrics::compute(s.riwayat.page, s.riwayat.transactions.len(), PAGE_SIZE);
            m.range().len()
        },
        move |s: &AppState, i| {
            let m = PagerMetrics::compute(s.riwayat.page, s.riwayat.transactions.len(), PAGE_SIZE);
            let idx = m.range().start + i;
            Cow::Borrowed(s.riwayat.transactions[idx].id.as_str())
        },
    )
    .name("Daftar transaksi")
    .style(style)
    .zebra(true)
    .virtual_row_heights(move |s: &AppState, i| {
        let m = PagerMetrics::compute(s.riwayat.page, s.riwayat.transactions.len(), PAGE_SIZE);
        Some(row_height_for(
            &s.riwayat.transactions[m.range().start + i],
            narrow,
        ))
    })
    .virtual_row_heights_version(heights_version);

    if narrow {
        table_builder = table_builder
            .column(
                TableColumn::new("number", "Nomor")
                    .width(156.0)
                    .min(144.0)
                    .row_header(true),
            )
            .column(TableColumn::new("customer", "Pelanggan").flex(1.4).min(140.0))
            .column(
                TableColumn::new("total", "Total")
                    .width(156.0)
                    .min(136.0)
                    .align(Align::End),
            )
            .column(TableColumn::new("status", "Status").width(90.0).min(80.0));
    } else {
        table_builder = table_builder
            .column(
                TableColumn::new("number", "Nomor")
                    .width(158.0)
                    .min(140.0)
                    .row_header(true),
            )
            .column(TableColumn::new("time", "Waktu").width(152.0).min(136.0))
            .column(TableColumn::new("customer", "Pelanggan").flex(1.4).min(140.0))
            .column(TableColumn::new("method", "Metode").width(88.0).min(72.0))
            .column(
                TableColumn::new("total", "Total")
                    .width(164.0)
                    .min(138.0)
                    .align(Align::End),
            )
            .column(TableColumn::new("status", "Status").width(96.0).min(80.0));
    }

    let table_el = table_builder
        .cell(move |s: &AppState, i, col_id| {
            let trx = &s.riwayat.transactions[offset + i];
            match col_id {
                "number" if narrow => rune_kit::Cell::el(
                    col()
                        .w_full()
                        .gap(1.0)
                        .child(
                            text(&trx.number)
                                .font(mono_font)
                                .color(theme_copy.text_primary)
                                .single_line(),
                        )
                        .child(
                            text(format_date_time(&trx.created_at))
                                .font(body_style(11.0, 400.0))
                                .color(theme_copy.text_muted)
                                .single_line(),
                        ),
                )
                .label(format!(
                    "{}, {}",
                    trx.number,
                    format_date_time(&trx.created_at)
                )),
                "number" => rune_kit::Cell::text(&trx.number).mono(),
                "time" => rune_kit::Cell::text(format_date_time(&trx.created_at)),
                "customer" => {
                    let name = customer_display(trx);
                    let transfer_pill = has_transfer(trx).then(|| {
                        transfer_badge(&theme_copy, &kit)
                            .key(format!("riwayat-transfer-badge-{}", trx.id))
                    });
                    if narrow {
                        let mut top_row = row()
                            .w_full()
                            .gap(6.0)
                            .items_center()
                            .child(
                                el().grow(1.0).min_w(0.0).child(
                                    text(name)
                                        .font(cell_font)
                                        .color(theme_copy.text_primary)
                                        .truncate(),
                                ),
                            );
                        if let Some(pill) = transfer_pill {
                            top_row = top_row.child(pill);
                        }
                        let method = payment_method_label_str(&trx.payment_method);
                        rune_kit::Cell::el(
                            col().w_full().gap(1.0).child(top_row).child(
                                text(method)
                                    .font(body_style(11.0, 400.0))
                                    .color(theme_copy.text_muted)
                                    .single_line(),
                            ),
                        )
                        .label(if has_transfer(trx) {
                            format!("{name} (Transfer, {method})")
                        } else {
                            format!("{name} ({method})")
                        })
                    } else if let Some(pill) = transfer_pill {
                        rune_kit::Cell::el(
                            row()
                                .w_full()
                                .gap(6.0)
                                .items_center()
                                .child(
                                    el().grow(1.0).min_w(0.0).child(
                                        text(name)
                                            .font(cell_font)
                                            .color(theme_copy.text_primary)
                                            .truncate(),
                                    ),
                                )
                                .child(pill),
                        )
                        .label(format!("{name} (Transfer)"))
                    } else {
                        rune_kit::Cell::text(name)
                    }
                }
                "method" => rune_kit::Cell::text(payment_method_label_str(&trx.payment_method)),
                "total" => {
                    let revenue = transaction_revenue(trx);
                    if revenue != trx.total {
                        let revenue_text = format!("Pendapatan: {}", format_rupiah_i64(revenue));
                        let total_cell = col()
                            .w_full()
                            .items_end()
                            .gap(1.0)
                            .help(revenue_text.clone())
                            .child(
                                text(format_rupiah_i64(trx.total))
                                    .font(mono_font)
                                    .color(theme_copy.text_primary)
                                    .single_line(),
                            )
                            .child(
                                text(&revenue_text)
                                    .key(format!("riwayat-row-revenue-{}", trx.id))
                                    .font(body_style(11.0, 500.0))
                                    .color(theme_copy.text_muted)
                                    .truncate(),
                            );
                        rune_kit::Cell::el(total_cell).label(format!(
                            "{}, {}",
                            format_rupiah_i64(trx.total),
                            revenue_text
                        ))
                    } else {
                        rune_kit::Cell::text(format_rupiah_i64(trx.total)).mono()
                    }
                }
                _ => rune_kit::Cell::el(status_badge(&trx.status, &kit))
                    .label(status_label_str(&trx.status))
                    .fit_width(72.0),
            }
        })
        .row(move |s: &AppState, i, row_el| {
            let trx = &s.riwayat.transactions[offset + i];
            if trx.status == "batal" {
                row_el.opacity(0.75)
            } else {
                row_el
            }
        })
        .on_select(|s: &mut AppState, id, _| open_detail(s, id))
        .on_open(|s: &mut AppState, id, _| open_detail(s, id))
        .build(s, k)
        .h(table_height);

    card = card.child(
        col()
            .w_full()
            .radius(8.0)
            .clip_rounded(8.0)
            .border(1.0, t.border)
            .child(table_el),
    );

    if let Some(pager) = Pager::new(
        "riwayat-pager",
        metrics.page,
        r.transactions.len(),
        PAGE_SIZE,
        "transaksi",
    )
    .on_page(|s: &mut AppState, next_page, _| s.riwayat.page = next_page)
    .build(t, k)
    {
        card = card.child(pager);
    }

    card
}

fn detail_modal(s: &AppState, t: &ThemeTokens, k: &Kit, overlays: &mut Vec<El>) {
    let r = &s.riwayat;
    if !r.detail_open {
        return;
    }

    let title = r
        .selected_detail
        .as_ref()
        .map(|trx| format!("Detail {}", trx.number))
        .unwrap_or_else(|| "Detail transaksi".to_string());

    let mut modal = Modal::new("riwayat-detail-modal", title)
        .open(true)
        .width(620.0)
        .body_scrollable(true)
        .show_close_button(true)
        .close_on_backdrop(true)
        .on_close(|s: &mut AppState| close_detail(s));

    let mut footer = row().gap(8.0).items_center();

    if r.detail_loading {
        modal = modal.child(loading_box(
            "riwayat-detail-loading",
            "Memuat rincian transaksi…",
            t,
        ));
    } else if let Some(err) = &r.detail_error {
        let retry_id = r.selected_id.clone();
        modal = modal.child(
            app_ctx::error_banner(
                "riwayat-detail-error",
                "Gagal memuat rincian transaksi",
                err,
            )
            .variant(ErrorBannerVariant::Inline)
            .on_retry(move |s: &mut AppState| {
                if let Some(id) = &retry_id {
                    let id = id.clone();
                    open_detail(s, &id);
                }
            })
            .build(t, k),
        );
    } else if let Some(trx) = &r.selected_detail {
        let (clean_note, void_reason) = split_note_and_void_reason(trx.note.as_deref());
        let is_transfer_trx = has_transfer(trx);
        let items = trx.items.as_deref().unwrap_or(&[]);
        let transfers = trx.transfers.as_deref().unwrap_or(&[]);

        let mut header_badges = row().gap(6.0).items_center();
        if is_transfer_trx {
            header_badges = header_badges.child(
                transfer_badge(t, k).key("riwayat-detail-transfer-badge"),
            );
        }
        header_badges = header_badges.child(status_badge(&trx.status, k));

        let header_meta = row()
            .w_full()
            .justify_between()
            .items_center()
            .gap(12.0)
            .pb(12.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(&trx.number)
                            .font(body_style(15.0, 700.0))
                            .color(t.text_primary),
                    )
                    .child(
                        text(format_date_time(&trx.created_at))
                            .font(body_style(12.5, 400.0))
                            .color(t.text_muted),
                    ),
            )
            .child(header_badges);

        modal = modal.child(header_meta);

        if trx.status == "batal" {
            let reason_text = void_reason.unwrap_or("Tidak ada alasan pembatalan tercatat.");
            modal = modal.child(
                Callout::danger()
                    .title("Transaksi dibatalkan")
                    .description(reason_text)
                    .wrap_anywhere()
                    .build(k)
                    .key("riwayat-detail-void-reason"),
            );
        }

        let mut meta_card = col()
            .w_full()
            .px(14.0)
            .py(6.0)
            .radius(8.0)
            .fill(t.bg_subtle)
            .border(1.0, t.border)
            .child(info_row("Pelanggan", customer_display(trx), t))
            .child(info_row(
                "Metode bayar",
                payment_method_label_str(&trx.payment_method),
                t,
            ));

        if let Some(note) = clean_note {
            meta_card = meta_card.child(info_row("Catatan", note, t));
        }
        modal = modal.child(meta_card);

        if !items.is_empty() || !is_transfer_trx {
            let mut items_section = col().w_full().gap(8.0).child(
                text("Daftar layanan")
                    .font(body_style(13.5, 600.0))
                    .color(t.text_secondary),
            );

            if items.is_empty() {
                items_section = items_section.child(
                    text("Rincian item tidak tersedia.")
                        .font(body_style(12.5, 400.0))
                        .color(t.text_muted),
                );
            } else {
                let item_rows = col()
                    .key("riwayat-detail-items")
                    .w_full()
                    .radius(8.0)
                    .fill(t.bg_subtle)
                    .border(1.0, t.border)
                    .children(items.iter().enumerate().map(|(idx, item)| {
                        let is_last = idx + 1 == items.len();
                        let mut r = row()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .gap(12.0)
                            .px(14.0)
                            .py(10.0);
                        if !is_last {
                            r = r.border_sides([0.0, 0.0, 1.0, 0.0], t.border);
                        }
                        r.child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(&item.name_snapshot)
                                        .font(body_style(13.5, 600.0))
                                        .color(t.text_primary)
                                        .wrap(),
                                )
                                .child(
                                    text(format!(
                                        "{} {} × {}",
                                        format_qty(Some(item.qty as f64), 0),
                                        item.unit_snapshot,
                                        format_rupiah_i64(item.unit_price),
                                    ))
                                    .font(body_style(12.0, 400.0))
                                    .color(t.text_muted),
                                ),
                        )
                        .child(
                            text(format_rupiah_i64(item.subtotal))
                                .font(body_style(13.5, 600.0))
                                .color(t.text_primary),
                        )
                    }));
                items_section = items_section.child(item_rows);
            }
            modal = modal.child(items_section);
        }

        if is_transfer_trx {
            let mut transfers_section = col()
                .key("riwayat-detail-transfers-section")
                .w_full()
                .gap(8.0)
                .child(
                    text("Transfer")
                        .font(body_style(13.5, 600.0))
                        .color(t.text_secondary),
                );

            if transfers.is_empty() {
                transfers_section = transfers_section.child(
                    text("Rincian entri transfer tidak tersedia.")
                        .font(body_style(12.5, 400.0))
                        .color(t.text_muted),
                );
            } else {
                let transfer_rows = col()
                    .key("riwayat-detail-transfers")
                    .w_full()
                    .radius(8.0)
                    .fill(t.bg_subtle)
                    .border(1.0, t.border)
                    .children(transfers.iter().enumerate().map(|(idx, entry)| {
                        let is_last = idx + 1 == transfers.len();
                        let mut r = row()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .gap(12.0)
                            .px(14.0)
                            .py(10.0);
                        if !is_last {
                            r = r.border_sides([0.0, 0.0, 1.0, 0.0], t.border);
                        }
                        let mut left = col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(transfer_kind_label(&entry.kind))
                                    .font(body_style(13.5, 600.0))
                                    .color(t.text_primary),
                            )
                            .child(
                                text(format!(
                                    "Nominal: {} • Admin: {}",
                                    format_rupiah_i64(entry.amount),
                                    format_rupiah_i64(entry.fee),
                                ))
                                .font(body_style(12.0, 400.0))
                                .color(t.text_muted)
                                .wrap(),
                            );
                        if let Some(note) = entry
                            .note
                            .as_deref()
                            .map(str::trim)
                            .filter(|n| !n.is_empty())
                        {
                            left = left.child(
                                text(format!("Catatan: {note}"))
                                    .font(body_style(12.0, 400.0))
                                    .color(t.text_secondary)
                                    .wrap(),
                            );
                        }
                        r.child(left).child(
                            text(format_rupiah_i64(entry.amount.saturating_add(entry.fee)))
                                .font(body_style(13.5, 600.0))
                                .color(t.text_primary),
                        )
                    }));
                transfers_section = transfers_section.child(transfer_rows);
            }
            modal = modal.child(transfers_section);
        }

        let totals_card = if is_transfer_trx {
            let service_subtotal: i64 = items.iter().map(|i| i.subtotal).sum();
            let transfer_amount_sum: i64 = if !transfers.is_empty() {
                transfers.iter().map(|tr| tr.amount).sum()
            } else {
                trx.pass_through
            };
            let transfer_fee_sum: i64 = if !transfers.is_empty() {
                transfers.iter().map(|tr| tr.fee).sum()
            } else {
                transaction_revenue(trx).saturating_sub(service_subtotal)
            };
            let store_revenue = transaction_revenue(trx);

            let revenue_row = row()
                .key("riwayat-detail-store-revenue")
                .w_full()
                .justify_between()
                .items_center()
                .py(8.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                .child(
                    text("Pendapatan toko")
                        .font(body_style(13.5, 600.0))
                        .color(t.text_primary),
                )
                .child(
                    text(format_rupiah_i64(store_revenue))
                        .font(body_style(13.5, 700.0))
                        .color(t.success),
                );

            col()
                .key("riwayat-detail-totals")
                .w_full()
                .px(14.0)
                .py(6.0)
                .radius(8.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(info_row(
                    "Subtotal layanan",
                    &format_rupiah_i64(service_subtotal),
                    t,
                ))
                .child(info_row(
                    "Nominal transfer (diteruskan)",
                    &format_rupiah_i64(transfer_amount_sum),
                    t,
                ))
                .child(info_row(
                    "Biaya admin",
                    &format_rupiah_i64(transfer_fee_sum),
                    t,
                ))
                .child(info_row(
                    "Total dibayar pelanggan",
                    &format_rupiah_i64(trx.total),
                    t,
                ))
                .child(revenue_row)
                .child(info_row("Dibayar", &format_rupiah_i64(trx.paid), t))
                .child(info_row("Kembalian", &format_rupiah_i64(trx.change), t))
        } else {
            col()
                .key("riwayat-detail-totals")
                .w_full()
                .px(14.0)
                .py(6.0)
                .radius(8.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(info_row("Total", &format_rupiah_i64(trx.total), t))
                .child(info_row("Dibayar", &format_rupiah_i64(trx.paid), t))
                .child(info_row("Kembalian", &format_rupiah_i64(trx.change), t))
        };
        modal = modal.child(totals_card);

        if trx.status == "selesai" {
            let trx_for_void = trx.clone();
            footer = footer.child(
                Button::new("Batalkan transaksi")
                    .skin(danger_button_skin(t, k))
                    .on_press(move |s: &mut AppState| request_void(s, trx_for_void.clone()))
                    .build(k)
                    .key("riwayat-detail-void-btn"),
            );
        }
    }

    footer = footer.child(
        Button::new("Tutup")
            .skin(secondary_button_skin(t, k))
            .on_press(|s: &mut AppState| close_detail(s))
            .build(k)
            .key("riwayat-detail-close-btn"),
    );

    modal.footer(footer).build(k, overlays);
}

fn void_confirm_dialog(s: &AppState, t: &ThemeTokens, k: &Kit, overlays: &mut Vec<El>) {
    let r = &s.riwayat;
    let (title, message) = match &r.void_target {
        Some(trx) => (
            format!("Batalkan {}?", trx.number),
            format!(
                "Transaksi {} senilai {} akan diubah menjadi batal dan stok yang terpakai akan dikembalikan.",
                trx.number,
                format_rupiah_i64(trx.total),
            ),
        ),
        None => ("Batalkan transaksi?".to_string(), String::new()),
    };

    ConfirmDialog::new("riwayat-confirm-void", title, message)
        .open(r.void_target.is_some())
        .danger(true)
        .busy(r.void_busy)
        .confirm_label("Batalkan transaksi")
        .cancel_label("Kembali")
        .reason_label("Alasan pembatalan (opsional)")
        .reason_placeholder("Contoh: salah input jumlah / pelanggan batal")
        .with_reason(&r.void_reason, |s: &mut AppState| &mut s.riwayat.void_reason)
        .on_confirm(|s: &mut AppState| confirm_void(s))
        .on_cancel(|s: &mut AppState| {
            if !s.riwayat.void_busy {
                s.riwayat.void_target = None;
            }
        })
        .build(t, k, overlays);
}

/// Merender seluruh halaman Riwayat transaksi.
pub fn render(
    s: &AppState,
    cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let r = &s.riwayat;
    let _ = date_value_to_ymd;
    let (window_w, _) = cx.window_size();
    let narrow = window_w < 900.0;

    // Modal detail dirender sebelum ConfirmDialog agar ConfirmDialog selalu berada di lapisan paling atas.
    detail_modal(s, t, k, overlays);
    void_confirm_dialog(s, t, k, overlays);

    let reload_btn = Button::new("Muat ulang")
        .skin(secondary_button_skin(t, k))
        .icon(&icons::REFRESH)
        .disabled(r.loading || s.backend.is_none())
        .on_press(|s: &mut AppState| load_transactions(s))
        .build(k)
        .key("riwayat-reload-btn");

    col()
        .key("page-riwayat")
        .w_full()
        .gap(20.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap(16.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(page_header(
                            "Riwayat transaksi",
                            "Daftar transaksi kasir, rincian item, dan pembatalan transaksi.",
                            t,
                        )),
                )
                .child(reload_btn),
        )
        .child(filter_card(s, narrow, t, k, overlays))
        .child(summary_cards(s, narrow, t))
        .child(transactions_card(s, narrow, t, k))
}
