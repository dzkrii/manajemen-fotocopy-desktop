//! Halaman persediaan bahan.
use crate::format::format_qty;
use crate::pages::{body_style, page_header, section_card};
use crate::theme::ThemeTokens;
use crate::widgets::{Pager, PagerMetrics};
use crate::{AppState, app_ctx, backend::UiError};
use fotocopy_core::stock::StockItem;
use rune::{Cx, El, KeyEvent, Tx, col, row, text};
use rune_kit::Kit;

#[derive(Default)]
pub struct StokState {
    pub items: Vec<StockItem>,
    pub loading: bool,
    pub error: Option<UiError>,
    pub page: usize,
}

pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

pub fn on_enter(s: &mut AppState) {
    load(s);
}

fn load(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.stok.loading = true;
    s.stok.error = None;
    if !app_ctx::run_job(
        s,
        "stok.list",
        |b| b.stock_list(),
        |s, _, result| {
            s.stok.loading = false;
            match result {
                Ok(items) => s.stok.items = items,
                Err(err) => s.stok.error = Some(err),
            }
            true
        },
    ) {
        s.stok.loading = false;
    }
}

pub fn view(
    s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    _overlays: &mut Vec<El>,
) -> El {
    let state = &s.stok;
    let mut card = section_card(t, k);
    if state.loading {
        card = card.child(text("Memuat daftar stok…").color(t.text_secondary));
    } else if let Some(err) = &state.error {
        card = card.child(
            app_ctx::error_banner("stok-error", "Gagal memuat daftar stok.", err)
                .on_retry(|s: &mut AppState| load(s))
                .build(t, k),
        );
    } else if state.items.is_empty() {
        card = card.child(text("Belum ada item stok.").color(t.text_secondary));
    } else {
        let low = state.items.iter().filter(|item| item.is_low).count();
        if low > 0 {
            card = card.child(
                text(format!(
                    "Ada {low} item stok menipis (sama atau di bawah batas minimum)."
                ))
                .color(t.text_primary)
                .wrap(),
            );
        }
        let m = PagerMetrics::compute(state.page, state.items.len(), 20);
        for item in m.slice(&state.items) {
            let status = if item.qty <= 0.0 {
                "Habis"
            } else if item.is_low {
                "Menipis"
            } else {
                "Aman"
            };
            card = card.child(
                row()
                    .w_full()
                    .gap(16.0)
                    .child(
                        text(item.name.clone())
                            .font(body_style(14.0, 600.0))
                            .color(t.text_primary),
                    )
                    .child(
                        text(format!("{} {}", format_qty(Some(item.qty), 3), item.unit))
                            .color(t.text_secondary),
                    )
                    .child(
                        text(format!("Minimum: {}", format_qty(Some(item.min_qty), 3)))
                            .color(t.text_secondary),
                    )
                    .child(text(status).color(t.text_secondary)),
            );
        }
        if let Some(pager) = Pager::new("stok-pager", m.page, state.items.len(), 20, "barang stok")
            .on_page(|s: &mut AppState, page, _| s.stok.page = page)
            .build(t, k)
        {
            card = card.child(pager);
        }
    }
    col()
        .key("page-stok")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Stok",
            "Pantau stok kertas, toner, bahan jilid, dan riwayat pergerakan.",
            t,
        ))
        .child(card)
}
