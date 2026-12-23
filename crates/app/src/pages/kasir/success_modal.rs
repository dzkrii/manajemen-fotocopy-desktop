//! Modal struk transaksi berhasil (tanpa cetak; cetak struk ditunda).

use fotocopy_core::transactions::Transaction;
use rune::{El, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Button, ControlSize, Kit};

use crate::format::{
    PaymentMethod, format_date_time, format_qty, format_rupiah_i64, payment_method_label,
    unit_label,
};
use crate::kasir_logic::transfer_kind_label;
use crate::pages::body_style;
use crate::theme::ThemeTokens;
use crate::widgets::{Modal, primary_button_skin};
use crate::{AppState, icons};

fn parse_payment_method(method: &str) -> PaymentMethod {
    match method {
        "transfer" => PaymentMethod::Transfer,
        "qris" => PaymentMethod::Qris,
        _ => PaymentMethod::Tunai,
    }
}

fn dismiss_and_focus_search(s: &mut AppState, tx: &mut Tx) {
    s.kasir.cart.dismiss_success();
    tx.focus("kasir-search", true);
}

pub(super) fn view(
    trx: Option<&Transaction>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) {
    let Some(trx) = trx else {
        return;
    };

    let head = row()
        .key("kasir-success-head")
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .items_center()
        .radius(6.0)
        .fill(t.success_soft)
        .border(1.0, t.success_border)
        .child(
            el().size(36.0, 36.0)
                .radius(18.0)
                .center()
                .fill(t.success)
                .child(icon(&icons::CHECK, 18.0).color(t.success_contrast)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text("Pembayaran diterima")
                        .font(body_style(14.0, 700.0))
                        .color(t.text_primary),
                )
                .child(
                    text(format!(
                        "{} · {}",
                        trx.number,
                        format_date_time(&trx.created_at)
                    ))
                    .font(body_style(12.0, 600.0))
                    .color(t.text_secondary),
                ),
        );

    let mut content = col().w_full().gap(10.0).child(head);

    if trx.customer_name.is_some() || trx.note.is_some() {
        let mut meta = col()
            .key("kasir-success-customer")
            .w_full()
            .padding(10.0)
            .gap(4.0)
            .radius(6.0)
            .fill(t.bg_subtle)
            .border(1.0, t.border);

        if let Some(name) = &trx.customer_name {
            meta = meta.child(
                row()
                    .w_full()
                    .justify_between()
                    .gap(12.0)
                    .child(
                        text("Pelanggan")
                            .font(body_style(13.0, 500.0))
                            .color(t.text_muted),
                    )
                    .child(
                        text(name)
                            .font(body_style(13.0, 600.0))
                            .color(t.text_primary)
                            .wrap(),
                    ),
            );
        }
        if let Some(note) = &trx.note {
            meta = meta.child(
                row()
                    .w_full()
                    .justify_between()
                    .gap(12.0)
                    .child(
                        text("Catatan")
                            .font(body_style(13.0, 500.0))
                            .color(t.text_muted),
                    )
                    .child(
                        text(note)
                            .font(body_style(13.0, 500.0))
                            .color(t.text_primary)
                            .wrap(),
                    ),
            );
        }
        content = content.child(meta);
    }

    let has_items = trx.items.as_ref().is_some_and(|v| !v.is_empty());
    let has_transfers = trx.transfers.as_ref().is_some_and(|v| !v.is_empty());
    if has_items || has_transfers {
        let mut entries = Vec::new();
        if let Some(items) = &trx.items {
            for item in items {
                entries.push(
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
                                    text(&item.name_snapshot)
                                        .font(body_style(13.0, 600.0))
                                        .color(t.text_primary)
                                        .wrap(),
                                )
                                .child(
                                    text(format!(
                                        "{} {} × {}",
                                        format_qty(Some(item.qty as f64), 0),
                                        unit_label(&item.unit_snapshot).to_lowercase(),
                                        format_rupiah_i64(item.unit_price),
                                    ))
                                    .font(body_style(12.0, 400.0))
                                    .color(t.text_muted),
                                ),
                        )
                        .child(
                            text(format_rupiah_i64(item.subtotal))
                                .font(body_style(13.0, 700.0))
                                .color(t.text_primary),
                        ),
                );
            }
        }
        if let Some(transfers) = &trx.transfers {
            for tr in transfers {
                let mut left = col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(format!("{} (BRILink)", transfer_kind_label(&tr.kind)))
                            .font(body_style(13.0, 600.0))
                            .color(t.text_primary)
                            .wrap(),
                    )
                    .child(
                        text(format!(
                            "Nominal {} + Admin {}",
                            format_rupiah_i64(tr.amount),
                            format_rupiah_i64(tr.fee),
                        ))
                        .font(body_style(12.0, 400.0))
                        .color(t.text_muted),
                    );
                if let Some(note) = tr.note.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    left = left.child(
                        text(note)
                            .font(body_style(11.0, 400.0))
                            .color(t.text_muted)
                            .truncate(),
                    );
                }
                entries.push(
                    row()
                        .w_full()
                        .justify_between()
                        .items_start()
                        .gap(12.0)
                        .child(left)
                        .child(
                            text(format_rupiah_i64(tr.amount.saturating_add(tr.fee)))
                                .font(body_style(13.0, 700.0))
                                .color(t.text_primary),
                        ),
                );
            }
        }
        let items_list = col()
            .key("kasir-success-items")
            .w_full()
            .max_h(220.0)
            .scroll(ScrollSpec::default())
            .gap(8.0)
            .padding(10.0)
            .radius(6.0)
            .fill(t.bg_subtle)
            .border(1.0, t.border)
            .children(entries);
        content = content.child(items_list);
    }

    let pm_label = payment_method_label(parse_payment_method(&trx.payment_method));
    let totals = col()
        .key("kasir-success-totals")
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(6.0)
        .fill(t.bg_subtle)
        .border(1.0, t.border)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text(format!("Total ({pm_label})"))
                        .font(body_style(13.0, 500.0))
                        .color(t.text_secondary),
                )
                .child(
                    text(format_rupiah_i64(trx.total))
                        .font(body_style(13.0, 700.0))
                        .color(t.text_primary),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text("Dibayar")
                        .font(body_style(13.0, 500.0))
                        .color(t.text_secondary),
                )
                .child(
                    text(format_rupiah_i64(trx.paid))
                        .font(body_style(13.0, 700.0))
                        .color(t.text_primary),
                ),
        )
        .child(
            row()
                .w_full()
                .mt(4.0)
                .px(10.0)
                .py(8.0)
                .justify_between()
                .items_center()
                .radius(6.0)
                .fill(t.success_soft)
                .border(1.0, t.success_border)
                .child(
                    text("Kembalian")
                        .font(body_style(13.0, 700.0))
                        .color(t.success),
                )
                .child(
                    text(format_rupiah_i64(trx.change))
                        .font(body_style(16.0, 800.0))
                        .color(t.success),
                ),
        );

    content = content.child(totals);

    let new_trx_btn = Button::new("Transaksi baru")
        .skin(primary_button_skin(t, k))
        .control_size(ControlSize::Large)
        .press_on_return(true)
        .on_press(dismiss_and_focus_search)
        .build(k)
        .w_full()
        .key("kasir-new-trx-btn");

    Modal::new("kasir-success-modal", "Transaksi berhasil")
        .open(true)
        .width(430.0)
        .show_close_button(false)
        .focus_return("kasir-search")
        .child(content)
        .footer(el().w_full().child(new_trx_btn))
        .on_close_tx(dismiss_and_focus_search)
        .build(k, overlays);
}
