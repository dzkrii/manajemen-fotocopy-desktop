//! Halaman katalog layanan.

use fotocopy_core::{services::Service, stock::StockItem};
use rune::{Cx, El, KeyEvent, Tx, col};
use rune_kit::{Card, Kit};

use crate::backend::UiError;
use crate::format::format_rupiah_i64;
use crate::pages::{info_row, page_header};
use crate::theme::ThemeTokens;
use crate::widgets::{Pager, PagerMetrics};
use crate::{AppState, app_ctx};

/// Data katalog dan status pemuatan halaman.
#[derive(Default)]
pub struct LayananState {
    pub services: Vec<Service>,
    pub stock: Vec<StockItem>,
    pub loading: bool,
    pub error: Option<UiError>,
    pub page: usize,
}

pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Memuat layanan termasuk yang nonaktif dan daftar bahan pada worker.
pub fn on_enter(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.layanan.loading = true;
    s.layanan.error = None;
    let started = app_ctx::run_job(
        s,
        "layanan.list",
        |b| Ok((b.services_list(true)?, b.stock_list()?)),
        |s, _tx, result| {
            s.layanan.loading = false;
            match result {
                Ok((services, stock)) => {
                    s.layanan.services = services;
                    s.layanan.stock = stock;
                }
                Err(err) => s.layanan.error = Some(err),
            }
            true
        },
    );
    if !started {
        s.layanan.loading = false;
    }
}

pub fn view(
    s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    _overlays: &mut Vec<El>,
) -> El {
    let state = &s.layanan;
    let metrics = PagerMetrics::compute(state.page, state.services.len(), 20);
    let mut content = col().w_full().gap(12.0);
    if state.loading {
        content = content.child(info_row("Status", "Memuat layanan...", t));
    } else if let Some(err) = &state.error {
        content = content.child(
            app_ctx::error_banner("layanan-error", "Gagal memuat layanan", err)
                .on_retry(|s: &mut AppState| on_enter(s))
                .build(t, k),
        );
    } else if state.services.is_empty() {
        content = content.child(info_row("Layanan", "Belum ada layanan.", t));
    } else {
        for service in metrics.slice(&state.services) {
            content = content.child(info_row(
                &service.name,
                &format!(
                    "{} · {} / {} · {}",
                    service.category,
                    format_rupiah_i64(service.price),
                    service.unit,
                    if service.active { "Aktif" } else { "Nonaktif" }
                ),
                t,
            ));
        }
        content = content.children(
            Pager::new(
                "layanan-pager",
                metrics.page,
                state.services.len(),
                20,
                "layanan",
            )
            .on_page(|s: &mut AppState, page, _| s.layanan.page = page)
            .build(t, k),
        );
    }
    col()
        .key("page-layanan")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Layanan",
            "Atur tarif dasar, tier harga grosir, dan pemakaian stok otomatis.",
            t,
        ))
        .child(
            Card::new()
                .title("Daftar Layanan & Tarif", None)
                .child(content)
                .build(k),
        )
}
