//! Modal tambah dan ubah entri Transfer / BRILink di halaman Kasir.

use rune::{El, TextStyle, Tx, col, row, text};
use rune_kit::{
    Button, Callout, ControlSize, Field, Kit, Select, SelectAppearance, SelectOption, TextInput,
};

use crate::AppState;
use crate::format::format_rupiah_i64;
use crate::kasir_logic::TRANSFER_KINDS;
use crate::pages::body_style;
use crate::theme::ThemeTokens;
use crate::widgets::{Modal, primary_button_skin, secondary_button_skin};

use super::{
    format_rp_field_value, parse_signed_digits, sanitize_signed_digits,
    set_edit_preserving_focus,
};

fn parse_preview_rp(raw: &str) -> i64 {
    parse_signed_digits(raw).unwrap_or(0).max(0)
}

pub(super) fn view(
    s: &AppState,
    window_width: f32,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) {
    let tm = &s.kasir.transfer_modal;
    if !tm.open {
        return;
    }

    let mut select_overlays = Vec::new();

    let kind_options = TRANSFER_KINDS
        .into_iter()
        .map(|(id, label)| SelectOption::new(id, label));
    let kind_field = Field::new()
        .label("Jenis transaksi")
        .control(
            Select::options("kasir-transfer-kind", kind_options)
                .label("Jenis transaksi")
                .appearance(SelectAppearance::Field)
                .fill()
                .current(Some(&tm.kind))
                .open_state(&tm.kind_select, |s: &mut AppState| {
                    &mut s.kasir.transfer_modal.kind_select
                })
                .on_choose(|s: &mut AppState, id, _| {
                    s.kasir.transfer_modal.kind = id.to_string();
                    s.kasir.transfer_modal.error = None;
                })
                .build(k, &mut select_overlays),
        )
        .build(k);

    let amount_input = TextInput::new(&tm.amount_edit)
        .label("Nominal transfer")
        .placeholder("0")
        .leading(
            text("Rp")
                .font(body_style(12.0, 600.0))
                .color(t.text_muted),
        )
        .height(34.0)
        .width(None)
        .text_style(TextStyle::new(13.5, 600.0))
        .select_all_on_focus(true)
        .on_edit(|s: &mut AppState| &mut s.kasir.transfer_modal.amount_edit)
        .on_change(|s: &mut AppState, _| {
            let raw = s.kasir.transfer_modal.amount_edit.text.clone();
            let cleaned = sanitize_signed_digits(&raw);
            if cleaned != raw {
                set_edit_preserving_focus(
                    &mut s.kasir.transfer_modal.amount_edit,
                    cleaned.clone(),
                    false,
                );
            }
            s.kasir.transfer_modal.amount_raw = cleaned;
            s.kasir.transfer_modal.error = None;
        })
        .on_focus_change(|s: &mut AppState, focused, _| {
            s.kasir.transfer_modal.amount_focused = focused;
            let next = format_rp_field_value(&s.kasir.transfer_modal.amount_raw, focused, false);
            set_edit_preserving_focus(&mut s.kasir.transfer_modal.amount_edit, next, true);
        })
        .on_submit(|s: &mut AppState, _| {
            s.kasir.save_transfer_modal();
        })
        .build(k)
        .key("kasir-transfer-amount");

    let amount_field = Field::new()
        .label("Nominal transfer")
        .control(amount_input)
        .build(k);

    let fee_input = TextInput::new(&tm.fee_edit)
        .label("Biaya admin")
        .placeholder("0")
        .leading(
            text("Rp")
                .font(body_style(12.0, 600.0))
                .color(t.text_muted),
        )
        .height(34.0)
        .width(None)
        .text_style(TextStyle::new(13.5, 600.0))
        .select_all_on_focus(true)
        .on_edit(|s: &mut AppState| &mut s.kasir.transfer_modal.fee_edit)
        .on_change(|s: &mut AppState, _| {
            let raw = s.kasir.transfer_modal.fee_edit.text.clone();
            let cleaned = sanitize_signed_digits(&raw);
            if cleaned != raw {
                set_edit_preserving_focus(
                    &mut s.kasir.transfer_modal.fee_edit,
                    cleaned.clone(),
                    false,
                );
            }
            s.kasir.transfer_modal.fee_raw = cleaned;
            s.kasir.transfer_modal.error = None;
        })
        .on_focus_change(|s: &mut AppState, focused, _| {
            s.kasir.transfer_modal.fee_focused = focused;
            let next = format_rp_field_value(&s.kasir.transfer_modal.fee_raw, focused, true);
            set_edit_preserving_focus(&mut s.kasir.transfer_modal.fee_edit, next, true);
        })
        .on_submit(|s: &mut AppState, _| {
            s.kasir.save_transfer_modal();
        })
        .build(k)
        .key("kasir-transfer-fee");

    let fee_field = Field::new()
        .label("Biaya admin")
        .control(fee_input)
        .build(k);

    let money_row = row()
        .w_full()
        .gap(10.0)
        .items_start()
        .child(col().grow(1.0).min_w(0.0).child(amount_field))
        .child(col().grow(1.0).min_w(0.0).child(fee_field));

    let note_len = tm.note_edit.text.trim().chars().count();
    let note_input = TextInput::new(&tm.note_edit)
        .label("Catatan tujuan atau pelanggan")
        .placeholder("Mis. BCA a.n. Budi / No. tujuan (opsional)")
        .height(34.0)
        .width(None)
        .on_edit(|s: &mut AppState| &mut s.kasir.transfer_modal.note_edit)
        .on_change(|s: &mut AppState, _| {
            s.kasir.transfer_modal.error = None;
        })
        .on_submit(|s: &mut AppState, _| {
            s.kasir.save_transfer_modal();
        })
        .build(k)
        .key("kasir-transfer-note");

    let note_field = col()
        .w_full()
        .gap(4.0)
        .child(
            Field::new()
                .label("Catatan tujuan / pelanggan (opsional)")
                .control(note_input)
                .build(k),
        )
        .child(
            row().w_full().justify_end().child(
                text(format!("{note_len}/200 karakter"))
                    .font(body_style(11.0, 500.0))
                    .color(if note_len > 200 {
                        t.danger
                    } else {
                        t.text_muted
                    }),
            ),
        );

    let live_amount = parse_preview_rp(&tm.amount_raw);
    let live_fee = parse_preview_rp(&tm.fee_raw);
    let live_total = live_amount.saturating_add(live_fee);
    let summary_box = col()
        .key("kasir-transfer-summary")
        .role("status")
        .w_full()
        .padding(10.0)
        .gap(2.0)
        .radius(8.0)
        .fill(t.success_soft)
        .border(1.0, t.success_border)
        .child(
            text(format!(
                "Pelanggan membayar: {} + {} = {} · Pendapatan toko (admin): {}",
                format_rupiah_i64(live_amount),
                format_rupiah_i64(live_fee),
                format_rupiah_i64(live_total),
                format_rupiah_i64(live_fee),
            ))
            .font(body_style(12.5, 600.0))
            .color(t.text_primary)
            .wrap(),
        );

    let mut body = col()
        .w_full()
        .gap(12.0)
        .child(kind_field)
        .child(money_row)
        .child(note_field)
        .child(summary_box);

    if let Some(err) = &tm.error {
        body = body.child(
            Callout::danger()
                .role("alert")
                .description(err)
                .wrap_anywhere()
                .build(k)
                .key("kasir-transfer-error"),
        );
    }

    let cancel_btn = Button::new("Batal")
        .skin(secondary_button_skin(t, k))
        .control_size(ControlSize::Regular)
        .on_press(|s: &mut AppState| {
            s.kasir.close_transfer_modal();
        })
        .build(k)
        .key("kasir-transfer-cancel");

    let save_label = if tm.editing_index.is_some() {
        "Simpan perubahan"
    } else {
        "Simpan"
    };
    let save_btn = Button::new(save_label)
        .skin(primary_button_skin(t, k))
        .control_size(ControlSize::Regular)
        .on_press(|s: &mut AppState| {
            s.kasir.save_transfer_modal();
        })
        .build(k)
        .key("kasir-transfer-save");

    let footer = row()
        .w_full()
        .justify_end()
        .gap(8.0)
        .child(cancel_btn)
        .child(save_btn);

    let title = if tm.editing_index.is_some() {
        "Ubah transfer"
    } else {
        "Tambah transfer"
    };
    let modal_width = (window_width - 32.0).clamp(320.0, 480.0);

    Modal::new("kasir-transfer-modal", title)
        .open(true)
        .width(modal_width)
        .show_close_button(true)
        .focus_return("kasir-transfer-tile")
        .child(body)
        .footer(footer)
        .on_close_tx(|s: &mut AppState, _tx: &mut Tx| {
            s.kasir.close_transfer_modal();
        })
        .build(k, overlays);
    overlays.extend(select_overlays);
}
