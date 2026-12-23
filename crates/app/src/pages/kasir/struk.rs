//! Panel kanan Etalase Kasir: struk berjalan, item, qty, metode bayar, dan checkout.

use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{
    Badge, BadgeVariant, Button, Callout, ControlSize, Kit, SegmentedControl, TextInput,
};

use crate::format::{
    PAYMENT_METHODS, format_qty, format_rupiah_i64, resolve_effective_unit_price,
};
use crate::kasir_logic::{CartEntry, KasirCart, TransferLine, transfer_kind_label};
use crate::pages::body_style;
use crate::theme::ThemeTokens;
use crate::widgets::{ConfirmDialog, primary_button_skin};
use crate::{AppState, icons};

use super::{KasirState, sanitize_digits, submit_checkout};

const QUICK_CASH_CHIPS: [(&str, i64); 5] = [
    ("5rb", 5_000),
    ("10rb", 10_000),
    ("20rb", 20_000),
    ("50rb", 50_000),
    ("100rb", 100_000),
];

fn receipt_perforation(t: &ThemeTokens) -> El {
    el().w_full().h(1.0).fill(t.border_strong)
}

fn header_bar(ks: &KasirState, t: &ThemeTokens) -> El {
    let rows_count = ks.cart.cart.len() + ks.cart.transfers.len();
    let total_items = ks.cart.total_items();
    let is_empty = ks.cart.cart.is_empty() && ks.cart.transfers.is_empty();
    let disabled = is_empty || ks.cart.submitting;

    let summary_text = if ks.cart.transfers.is_empty() {
        format!(
            "{} baris · {} qty",
            format_qty(Some(rows_count as f64), 0),
            format_qty(Some(total_items as f64), 0),
        )
    } else if ks.cart.cart.is_empty() {
        format!(
            "{} baris · {} transfer",
            format_qty(Some(rows_count as f64), 0),
            format_qty(Some(ks.cart.transfers.len() as f64), 0),
        )
    } else {
        format!(
            "{} baris · {} qty · {} transfer",
            format_qty(Some(rows_count as f64), 0),
            format_qty(Some(total_items as f64), 0),
            format_qty(Some(ks.cart.transfers.len() as f64), 0),
        )
    };

    let mut clear_btn = row()
        .key("kasir-clear-btn")
        .role("button")
        .label("Kosongkan struk")
        .focusable(!disabled)
        .press_on_return()
        .disabled(disabled)
        .min_h(30.0)
        .px(10.0)
        .gap(5.0)
        .items_center()
        .radius(6.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
        .child(icon(&icons::TRASH, 13.0).color(if disabled {
            t.text_muted
        } else {
            t.text_secondary
        }))
        .child(
            text("Kosongkan")
                .font(body_style(12.0, 600.0))
                .color(if disabled {
                    t.text_muted
                } else {
                    t.text_secondary
                }),
        );

    if !disabled {
        clear_btn = clear_btn
            .hover_fill(t.danger_soft)
            .press_fill(t.bg_active)
            .on_press(|s: &mut AppState| {
                s.kasir.confirm_clear_open = true;
            });
    }

    row()
        .w_full()
        .px(12.0)
        .py(8.0)
        .justify_between()
        .items_center()
        .gap(8.0)
        .fill(t.bg_subtle)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .items_baseline()
                .flex_wrap()
                .gap(8.0)
                .child(
                    text("Struk berjalan")
                        .font(body_style(13.0, 700.0))
                        .color(t.text_primary),
                )
                .child(
                    text(summary_text)
                        .key("kasir-struk-count")
                        .font(body_style(11.0, 500.0))
                        .color(t.text_muted),
                ),
        )
        .child(clear_btn)
}

fn customer_fold(ks: &KasirState, t: &ThemeTokens, k: &Kit) -> El {
    let has_info =
        !ks.cart.customer_name.trim().is_empty() || !ks.cart.note.trim().is_empty();

    let mut label_row = row().grow(1.0).min_w(0.0).items_center().gap(6.0);
    if has_info && !ks.customer_open {
        let preview = if !ks.cart.customer_name.trim().is_empty() {
            ks.cart.customer_name.trim().to_string()
        } else {
            "Catatan tersimpan".to_string()
        };
        label_row = label_row
            .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent))
            .child(
                text(preview)
                    .font(body_style(12.0, 500.0))
                    .color(t.text_secondary)
                    .truncate(),
            );
    } else {
        label_row = label_row.child(
            text("Pelanggan & catatan (opsional)")
                .font(body_style(12.0, 500.0))
                .color(t.text_secondary),
        );
    }

    let toggle = row()
        .key("kasir-customer-toggle")
        .role("button")
        .label("Pelanggan dan catatan opsional")
        .expanded(ks.customer_open)
        .focusable(true)
        .press_on_return()
        .w_full()
        .px(12.0)
        .py(6.0)
        .justify_between()
        .items_center()
        .gap(8.0)
        .fill(t.bg_surface)
        .hover_fill(t.bg_hover)
        .press_fill(t.bg_active)
        .on_press(|s: &mut AppState| {
            s.kasir.customer_open = !s.kasir.customer_open;
        })
        .child(label_row)
        .child(
            text(if ks.customer_open { "Tutup" } else { "Isi" })
                .font(body_style(11.0, 600.0))
                .color(t.accent),
        );

    let mut fold = col()
        .key("kasir-customer-fold")
        .w_full()
        .fill(t.bg_surface)
        .child(toggle);

    if ks.customer_open {
        let customer_input = TextInput::new(&ks.customer_name_edit)
            .label("Nama pelanggan")
            .placeholder("Nama pelanggan (opsional)")
            .width(None)
            .height(32.0)
            .max_len(100)
            .disabled(ks.cart.submitting)
            .on_edit(|s: &mut AppState| &mut s.kasir.customer_name_edit)
            .on_change(|s: &mut AppState, _| {
                s.kasir.cart.customer_name = s.kasir.customer_name_edit.text.clone();
            })
            .build(k)
            .key("kasir-customer-name");

        let note_input = TextInput::new(&ks.note_edit)
            .label("Catatan transaksi")
            .placeholder("Catatan (mis. jilid warna biru)")
            .width(None)
            .height(32.0)
            .max_len(200)
            .disabled(ks.cart.submitting)
            .on_edit(|s: &mut AppState| &mut s.kasir.note_edit)
            .on_change(|s: &mut AppState, _| {
                s.kasir.cart.note = s.kasir.note_edit.text.clone();
            })
            .build(k)
            .key("kasir-note");

        fold = fold.child(
            col()
                .key("kasir-customer-fields")
                .w_full()
                .px(12.0)
                .pb(10.0)
                .pt(2.0)
                .gap(6.0)
                .child(customer_input)
                .child(note_input),
        );
    }

    fold
}

fn step_button(
    key: String,
    a11y_label: String,
    glyph: &'static rune::Icon,
    disabled: bool,
    t: &ThemeTokens,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let mut btn = el()
        .key(key)
        .role("button")
        .label(a11y_label)
        .focusable(!disabled)
        .press_on_return()
        .disabled(disabled)
        .size(30.0, 30.0)
        .center()
        .fill(t.bg_subtle)
        .child(icon(glyph, 12.0).color(t.text_secondary));

    if !disabled {
        btn = btn
            .hover_fill(t.bg_hover)
            .press_fill(t.bg_active)
            .on_press(on_press);
    }
    btn
}

fn receipt_line(
    entry: &CartEntry,
    qty_edit: &rune::TextEdit,
    submitting: bool,
    t: &ThemeTokens,
    k: &Kit,
) -> El {
    let service_id = entry.service.id.clone();
    let unit_price = KasirCart::unit_price(entry);
    let subtotal = unit_price * entry.qty;

    let price_tiers: Vec<crate::format::PriceTier> = entry
        .service
        .tiers
        .iter()
        .map(|tier| crate::format::PriceTier {
            id: tier.id.clone(),
            service_id: entry.service.id.clone(),
            min_qty: tier.min_qty as f64,
            price: tier.price as f64,
        })
        .collect();
    let (_, applied_tier) =
        resolve_effective_unit_price(entry.service.price as f64, &price_tiers, entry.qty as f64);

    let mut remove_btn = el()
        .key(format!("kasir-line-remove-{service_id}"))
        .role("button")
        .label(format!("Hapus {}", entry.service.name))
        .focusable(!submitting)
        .press_on_return()
        .disabled(submitting)
        .size(30.0, 30.0)
        .center()
        .radius(6.0)
        .child(icon(&icons::CLOSE, 13.0).color(t.text_muted));

    if !submitting {
        let rm_id = service_id.clone();
        remove_btn = remove_btn
            .hover_fill(t.danger_soft)
            .press_fill(t.bg_active)
            .on_press(move |s: &mut AppState| {
                s.kasir.remove_from_cart(&rm_id);
            });
    }

    let top_row = row()
        .w_full()
        .justify_between()
        .items_start()
        .gap(8.0)
        .child(
            text(&entry.service.name)
                .font(body_style(13.0, 600.0))
                .color(t.text_primary)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(remove_btn);

    let mut unit_wrap = row()
        .key(format!("kasir-line-unit-{service_id}"))
        .items_center()
        .flex_wrap()
        .gap(5.0)
        .min_w(0.0)
        .child(
            text(format!("@ {}", format_rupiah_i64(unit_price)))
                .font(body_style(12.0, 500.0))
                .color(t.text_muted)
                .key(format!("kasir-line-unit-price-{service_id}")),
        );

    if let Some(tier) = applied_tier {
        unit_wrap = unit_wrap.child(
            Badge::new(format!("Tier {}+", format_qty(Some(tier.min_qty), 0)))
                .variant(BadgeVariant::Success)
                .build(k)
                .key(format!("kasir-line-tier-{service_id}")),
        );
    }

    let dec_id = service_id.clone();
    let dec_qty = entry.qty;
    let dec_btn = step_button(
        format!("kasir-line-dec-{service_id}"),
        format!("Kurangi jumlah {}", entry.service.name),
        &icons::MINUS,
        submitting,
        t,
        move |s: &mut AppState, _| {
            if dec_qty <= 1 {
                s.kasir.remove_from_cart(&dec_id);
            } else {
                s.kasir.update_qty(&dec_id, (dec_qty - 1) as f64, true);
            }
        },
    );

    let inc_id = service_id.clone();
    let inc_qty = entry.qty;
    let inc_btn = step_button(
        format!("kasir-line-inc-{service_id}"),
        format!("Tambah jumlah {}", entry.service.name),
        &icons::PLUS,
        submitting,
        t,
        move |s: &mut AppState, _| {
            s.kasir.update_qty(&inc_id, (inc_qty + 1) as f64, true);
        },
    );

    let edit_id = service_id.clone();
    let change_id = service_id.clone();
    let focus_id = service_id.clone();
    let qty_input = TextInput::new(qty_edit)
        .label(format!("Jumlah {}", entry.service.name))
        .width(Some(54.0))
        .height(30.0)
        .plain()
        .text_style(TextStyle::new(12.0, 600.0))
        .select_all_on_focus(true)
        .disabled(submitting)
        .on_edit_opt(move |s: &mut AppState| s.kasir.qty_edits.get_mut(&edit_id))
        .on_change(move |s: &mut AppState, _| {
            let raw = s
                .kasir
                .qty_edits
                .get(&change_id)
                .map(|e| e.text.clone())
                .unwrap_or_default();
            let digits = sanitize_digits(&raw);
            if digits != raw
                && let Some(edit) = s.kasir.qty_edits.get_mut(&change_id)
            {
                *edit = TextEdit::new(&digits);
            }
            if digits.is_empty() {
                return;
            }
            if let Ok(parsed) = digits.parse::<i64>() {
                let clamped = parsed.min(1_000_000);
                if clamped != parsed
                    && let Some(edit) = s.kasir.qty_edits.get_mut(&change_id)
                {
                    *edit = TextEdit::new(clamped.to_string());
                }
                if clamped > 0 {
                    s.kasir.update_qty(&change_id, clamped as f64, false);
                }
            }
        })
        .on_focus_change(move |s: &mut AppState, focused, _| {
            if focused {
                s.kasir.qty_focused_id = Some(focus_id.clone());
            } else {
                if s.kasir.qty_focused_id.as_deref() == Some(focus_id.as_str()) {
                    s.kasir.qty_focused_id = None;
                }
                let raw = s
                    .kasir
                    .qty_edits
                    .get(&focus_id)
                    .map(|e| e.text.clone())
                    .unwrap_or_default();
                let digits = sanitize_digits(&raw);
                if digits.is_empty() {
                    s.kasir.sync_qty_edit_for(&focus_id);
                } else if let Ok(parsed) = digits.parse::<i64>() {
                    if parsed <= 0 {
                        s.kasir.remove_from_cart(&focus_id);
                    } else {
                        s.kasir.sync_qty_edit_for(&focus_id);
                    }
                }
            }
        })
        .on_submit(|_: &mut AppState, tx: &mut Tx| {
            tx.blur();
        })
        .build(k)
        .key(format!("kasir-line-qty-{service_id}"));

    let stepper = row()
        .items_center()
        .radius(6.0)
        .clip_rounded(6.0)
        .border(1.0, t.border_strong)
        .fill(t.bg_surface)
        .child(dec_btn)
        .child(
            el().border_sides([0.0, 1.0, 0.0, 1.0], t.border)
                .child(qty_input),
        )
        .child(inc_btn);

    let controls_row = row()
        .items_center()
        .gap(8.0)
        .child(stepper)
        .child(
            text(format_rupiah_i64(subtotal))
                .font(body_style(13.0, 700.0))
                .color(t.text_primary),
        );

    let bottom_row = row()
        .w_full()
        .justify_between()
        .items_center()
        .flex_wrap()
        .gap(6.0)
        .child(unit_wrap)
        .child(controls_row);

    col()
        .key(format!("kasir-line-{service_id}"))
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(4.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(top_row)
        .child(bottom_row)
}

fn transfer_receipt_line(
    idx: usize,
    entry: &TransferLine,
    submitting: bool,
    t: &ThemeTokens,
    k: &Kit,
) -> El {
    let kind_label = transfer_kind_label(&entry.kind);
    let line_total = entry.amount.saturating_add(entry.fee);

    let mut edit_col = col()
        .key(format!("kasir-transfer-edit-{idx}"))
        .role("button")
        .label(format!("Ubah {kind_label} {}", format_rupiah_i64(line_total)))
        .focusable(!submitting)
        .press_on_return()
        .disabled(submitting)
        .grow(1.0)
        .min_w(0.0)
        .padding(4.0)
        .gap(3.0)
        .radius(6.0)
        .child(
            row()
                .w_full()
                .items_center()
                .flex_wrap()
                .gap(6.0)
                .child(
                    text(kind_label)
                        .font(body_style(13.0, 700.0))
                        .color(t.text_primary),
                )
                .child(
                    Badge::new("BRILink")
                        .variant(BadgeVariant::Success)
                        .non_live()
                        .build(k),
                ),
        )
        .child(
            text(format!(
                "Nominal {} + Admin {}",
                format_rupiah_i64(entry.amount),
                format_rupiah_i64(entry.fee),
            ))
            .font(body_style(12.0, 500.0))
            .color(t.text_secondary)
            .wrap(),
        );

    if let Some(note) = entry.note.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        edit_col = edit_col.child(
            text(note)
                .key(format!("kasir-transfer-note-{idx}"))
                .font(body_style(11.0, 400.0))
                .color(t.text_muted)
                .truncate(),
        );
    }

    if !submitting {
        edit_col = edit_col
            .hover_fill(t.bg_hover)
            .press_fill(t.bg_active)
            .on_press(move |s: &mut AppState| {
                s.kasir.open_edit_transfer_modal(idx);
            });
    }

    let mut remove_btn = el()
        .key(format!("kasir-transfer-remove-{idx}"))
        .role("button")
        .label(format!("Hapus {kind_label}"))
        .focusable(!submitting)
        .press_on_return()
        .disabled(submitting)
        .size(30.0, 30.0)
        .center()
        .radius(6.0)
        .child(icon(&icons::CLOSE, 13.0).color(t.text_muted));

    if !submitting {
        remove_btn = remove_btn
            .hover_fill(t.danger_soft)
            .press_fill(t.bg_active)
            .on_press(move |s: &mut AppState| {
                s.kasir.remove_transfer(idx);
            });
    }

    let right_col = col()
        .items_end()
        .gap(6.0)
        .child(remove_btn)
        .child(
            text(format_rupiah_i64(line_total))
                .key(format!("kasir-transfer-total-{idx}"))
                .font(body_style(13.0, 700.0))
                .color(t.text_primary),
        );

    row()
        .key(format!("kasir-transfer-line-{idx}"))
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .items_start()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(edit_col)
        .child(right_col)
}

struct QuickCashChip<'a> {
    key: String,
    label: &'a str,
    amount: i64,
    active: bool,
    disabled: bool,
    min_width: f32,
    grow_weight: f32,
}

fn quick_cash_chip(spec: QuickCashChip<'_>, t: &ThemeTokens) -> El {
    let mut chip = el()
        .key(spec.key)
        .role("button")
        .label(spec.label)
        .checked(spec.active)
        .focusable(!spec.disabled)
        .press_on_return()
        .disabled(spec.disabled)
        .grow(spec.grow_weight)
        .min_w(spec.min_width)
        .min_h(30.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .fill(if spec.active { t.accent_soft } else { t.bg_surface })
        .border(1.0, if spec.active { t.accent_border } else { t.border })
        .child(
            text(spec.label)
                .font(body_style(11.0, 600.0))
                .color(if spec.disabled {
                    t.text_muted
                } else if spec.active {
                    t.accent
                } else {
                    t.text_primary
                }),
        );

    if !spec.disabled {
        let amount = spec.amount;
        chip = chip
            .hover_fill(if spec.active { t.accent_soft } else { t.bg_hover })
            .press_fill(t.bg_active)
            .on_press(move |s: &mut AppState| {
                s.kasir.set_quick_cash(amount);
            });
    }
    chip
}

fn footer_block(ks: &KasirState, t: &ThemeTokens, k: &Kit) -> El {
    let is_empty = ks.cart.cart.is_empty() && ks.cart.transfers.is_empty();
    let total = ks.cart.grand_total();
    let paid = ks.cart.paid();
    let is_cash = ks.cart.payment_method() == "tunai";
    let is_insufficient = !is_empty && paid < total;
    let shortfall = (total - paid).max(0);

    let total_row = row()
        .w_full()
        .justify_between()
        .items_baseline()
        .gap(10.0)
        .child(
            text("TOTAL")
                .font(body_style(11.0, 700.0))
                .color(t.text_muted),
        )
        .child(
            text(format_rupiah_i64(total))
                .key("kasir-total-value")
                .font(body_style(20.0, 800.0))
                .color(t.text_primary),
        );

    let mut total_block = col()
        .key("kasir-total-row")
        .w_full()
        .gap(2.0)
        .child(total_row);

    if !ks.cart.transfers.is_empty() {
        let pass_through = ks.cart.pass_through();
        let fee_total = ks.cart.transfers_total().saturating_sub(pass_through);
        let note_text = if ks.cart.cart.is_empty() {
            format!(
                "Semua uang dari pelanggan (titipan {} + admin {})",
                format_rupiah_i64(pass_through),
                format_rupiah_i64(fee_total),
            )
        } else {
            format!(
                "Semua uang dari pelanggan (layanan {} + titipan {} + admin {})",
                format_rupiah_i64(ks.cart.total()),
                format_rupiah_i64(pass_through),
                format_rupiah_i64(fee_total),
            )
        };
        total_block = total_block.child(
            text(note_text)
                .key("kasir-total-transfer-note")
                .font(body_style(11.0, 500.0))
                .color(t.text_muted)
                .wrap(),
        );
    }

    let labels: [&str; 3] = [
        PAYMENT_METHODS[0].1,
        PAYMENT_METHODS[1].1,
        PAYMENT_METHODS[2].1,
    ];
    let selected_pm = match ks.cart.payment_method() {
        "transfer" => 1,
        "qris" => 2,
        _ => 0,
    };
    let pm_control = SegmentedControl::new(&labels, Some(selected_pm))
        .label("Metode pembayaran")
        .width(None)
        .segment_key(0, "kasir-pm-tunai")
        .segment_key(1, "kasir-pm-transfer")
        .segment_key(2, "kasir-pm-qris")
        .on_pick(|s: &mut AppState, idx, _| {
            let method = match idx {
                1 => "transfer",
                2 => "qris",
                _ => "tunai",
            };
            s.kasir.set_payment_method(method);
        })
        .build(k)
        .key("kasir-payment-method");

    let mut paid_input = TextInput::new(&ks.paid_edit)
        .label("Nominal bayar")
        .placeholder("0")
        .leading(
            text("Rp")
                .font(body_style(12.0, 600.0))
                .color(t.text_muted),
        )
        .height(36.0)
        .width(None)
        .text_style(TextStyle::new(14.0, 700.0))
        .disabled(!is_cash || ks.cart.submitting)
        .select_all_on_focus(true)
        .on_edit(|s: &mut AppState| &mut s.kasir.paid_edit)
        .on_change(|s: &mut AppState, _| {
            let raw = s.kasir.paid_edit.text.clone();
            let digits = sanitize_digits(&raw);
            if digits != raw {
                s.kasir.paid_edit = TextEdit::new(&digits);
            }
            s.kasir.cart.submit_error = None;
            s.kasir.cart.paid_input = digits;
        })
        .on_focus_change(|s: &mut AppState, focused, _| {
            s.kasir.paid_focused = focused;
            s.kasir.sync_paid_edit_from_cart();
        })
        .on_submit(|s: &mut AppState, tx: &mut Tx| {
            submit_checkout(s, tx);
        });

    if is_cash && paid > 0 {
        paid_input = paid_input
            .clear_button()
            .clear_button_label("Reset nominal bayar")
            .on_action(|s: &mut AppState, tx: &mut Tx| {
                s.kasir.cart.submit_error = None;
                s.kasir.cart.paid_input.clear();
                s.kasir.sync_paid_edit_from_cart();
                tx.focus("kasir-paid-input", true);
            });
    }

    let paid_row = row()
        .key("kasir-paid-row")
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            el().w(40.0).child(
                text("Bayar")
                    .font(body_style(12.0, 600.0))
                    .color(t.text_secondary),
            ),
        )
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .child(paid_input.build(k).key("kasir-paid-input")),
        );

    let mut pay_block = col().key("kasir-pay-block").w_full().gap(6.0).child(paid_row);

    if is_cash {
        let mut chips = row()
            .key("kasir-quick-cash")
            .w_full()
            .flex_wrap()
            .gap(4.0)
            .child(quick_cash_chip(
                QuickCashChip {
                    key: "kasir-cash-pas".to_string(),
                    label: "Uang pas",
                    amount: total,
                    active: total > 0 && paid == total,
                    disabled: total <= 0 || ks.cart.submitting,
                    min_width: 66.0,
                    grow_weight: 1.5,
                },
                t,
            ));

        for (label, amount) in QUICK_CASH_CHIPS {
            chips = chips.child(quick_cash_chip(
                QuickCashChip {
                    key: format!("kasir-cash-{amount}"),
                    label,
                    amount,
                    active: paid == amount,
                    disabled: ks.cart.submitting,
                    min_width: 42.0,
                    grow_weight: 1.0,
                },
                t,
            ));
        }
        pay_block = pay_block.child(chips);
    }

    let (chg_label, chg_value, chg_bg, chg_border, chg_fg) = if is_empty {
        (
            "Kembalian",
            "Rp 0".to_string(),
            t.bg_surface,
            t.border,
            t.text_muted,
        )
    } else if is_insufficient {
        (
            "Kurang",
            format!("-{}", format_rupiah_i64(shortfall)),
            t.danger_soft,
            t.danger_border,
            t.danger,
        )
    } else {
        (
            "Kembalian",
            format_rupiah_i64(ks.cart.change()),
            t.success_soft,
            t.success_border,
            t.success,
        )
    };

    let change_row = row()
        .key("kasir-change-row")
        .role("status")
        .w_full()
        .px(10.0)
        .py(6.0)
        .justify_between()
        .items_center()
        .gap(8.0)
        .radius(6.0)
        .fill(chg_bg)
        .border(1.0, chg_border)
        .child(text(chg_label).font(body_style(12.0, 600.0)).color(chg_fg))
        .child(text(chg_value).font(body_style(14.0, 800.0)).color(chg_fg));

    let checkout_label = if ks.cart.submitting {
        "Menyimpan transaksi…".to_string()
    } else if is_empty {
        "Bayar".to_string()
    } else if is_insufficient {
        format!("Nominal kurang ({})", format_rupiah_i64(shortfall))
    } else {
        format!("Bayar · {}", format_rupiah_i64(total))
    };

    let can_submit = ks.cart.can_submit();
    let checkout_btn = el().key("kasir-checkout-wrap").w_full().child(
        Button::new(checkout_label)
            .skin(primary_button_skin(t, k))
            .control_size(ControlSize::Large)
            .disabled(!can_submit)
            .trailing(
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(t.accent_kbd_bg)
                    .child(
                        text("Ctrl+Enter")
                            .font(TextStyle::new(11.0, 600.0))
                            .color(t.accent_contrast),
                    ),
            )
            .on_press(|s: &mut AppState, tx: &mut Tx| {
                submit_checkout(s, tx);
            })
            .build(k)
            .w_full()
            .key("kasir-checkout-btn"),
    );

    let mut footer = col()
        .key("kasir-struk-footer")
        .w_full()
        .gap(7.0)
        .px(12.0)
        .pb(10.0)
        .fill(t.bg_subtle)
        .child(receipt_perforation(t).key("kasir-footer-perf"))
        .child(total_block)
        .child(pm_control)
        .child(pay_block)
        .child(change_row);

    if let Some(err) = &ks.cart.submit_error {
        footer = footer.child(
            Callout::danger()
                .role("alert")
                .description(err)
                .wrap_anywhere()
                .build(k)
                .key("kasir-submit-error"),
        );
    }

    footer.child(checkout_btn)
}

pub(super) fn view(
    s: &AppState,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
    panel_width: Option<f32>,
    compact_vertical: bool,
) -> El {
    let ks = &s.kasir;

    ConfirmDialog::new(
        "kasir-confirm-clear",
        "Kosongkan struk?",
        "Semua item di struk berjalan akan dihapus. Transaksi belum disimpan.",
    )
    .open(ks.confirm_clear_open)
    .danger(true)
    .confirm_label("Kosongkan struk")
    .cancel_label("Batal")
    .on_confirm(|s: &mut AppState| {
        s.kasir.clear_cart();
    })
    .on_cancel(|s: &mut AppState| {
        s.kasir.confirm_clear_open = false;
    })
    .build(t, k, overlays);

    let lines_body = if ks.cart.cart.is_empty() && ks.cart.transfers.is_empty() {
        col()
            .key("kasir-struk-empty")
            .w_full()
            .min_h(120.0)
            .center()
            .padding(18.0)
            .gap(4.0)
            .child(
                text("Belum ada item di struk")
                    .font(body_style(13.0, 600.0))
                    .color(t.text_secondary),
            )
            .child(
                text("Klik layanan atau Transfer / BRILink di etalase untuk memulai.")
                    .font(body_style(12.0, 400.0))
                    .color(t.text_muted)
                    .wrap(),
            )
    } else {
        let fallback_edit = TextEdit::new("1");
        let mut lines = Vec::with_capacity(ks.cart.cart.len() + ks.cart.transfers.len());
        for entry in &ks.cart.cart {
            let edit = ks.qty_edits.get(&entry.service.id).unwrap_or(&fallback_edit);
            lines.push(receipt_line(entry, edit, ks.cart.submitting, t, k));
        }
        for (idx, transfer) in ks.cart.transfers.iter().enumerate() {
            lines.push(transfer_receipt_line(
                idx,
                transfer,
                ks.cart.submitting,
                t,
                k,
            ));
        }
        col()
            .key("kasir-struk-lines")
            .role("list")
            .label("Daftar item struk")
            .w_full()
            .children(lines)
    };

    let mut lines_wrap = col().w_full().child(lines_body);
    if !compact_vertical {
        lines_wrap = lines_wrap
            .grow(1.0)
            .min_h(72.0)
            .scroll(ScrollSpec::default());
    }

    let mut panel = col()
        .key("kasir-struk-panel")
        .role("region")
        .label("Struk transaksi berjalan")
        .min_w(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
        .child(header_bar(ks, t))
        .child(customer_fold(ks, t, k))
        .child(receipt_perforation(t))
        .child(lines_wrap)
        .child(footer_block(ks, t, k));

    panel = match panel_width {
        Some(w) => panel.w(w),
        None => panel.w_full(),
    };
    if !compact_vertical {
        panel = panel.h_full().min_h(0.0);
    }

    panel
}
