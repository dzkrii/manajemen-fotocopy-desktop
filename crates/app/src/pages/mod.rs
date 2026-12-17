//! Modul halaman aplikasi dan dispatcher navigasi.

pub mod kasir;
pub mod laporan;
pub mod layanan;
pub mod pengaturan;
pub mod riwayat;
pub mod stok;

use rune::{Color, Cx, El, Icon, Key, KeyEvent, TextStyle, Tx, col, el, row, text};
use rune_kit::{Callout, CalloutVariant, Kit};

use crate::AppState;
use crate::icons;
use crate::theme::ThemeTokens;

/// Halaman navigasi utama pada sidebar aplikasi.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NavPage {
    #[default]
    Kasir,
    Riwayat,
    Layanan,
    Stok,
    Laporan,
    Pengaturan,
}

impl NavPage {
    pub const ALL: [Self; 6] = [
        Self::Kasir,
        Self::Riwayat,
        Self::Layanan,
        Self::Stok,
        Self::Laporan,
        Self::Pengaturan,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Kasir => "Kasir",
            Self::Riwayat => "Riwayat",
            Self::Layanan => "Layanan",
            Self::Stok => "Stok",
            Self::Laporan => "Laporan",
            Self::Pengaturan => "Pengaturan",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Kasir => "kasir",
            Self::Riwayat => "riwayat",
            Self::Layanan => "layanan",
            Self::Stok => "stok",
            Self::Laporan => "laporan",
            Self::Pengaturan => "pengaturan",
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            Self::Kasir => &icons::CASHIER,
            Self::Riwayat => &icons::HISTORY,
            Self::Layanan => &icons::SERVICES,
            Self::Stok => &icons::STOCK,
            Self::Laporan => &icons::REPORT,
            Self::Pengaturan => &icons::SETTINGS,
        }
    }
}

/// Berpindah ke halaman `page` dan memicu pemuatan data awal halaman terkait bila terhubung ke backend.
pub fn navigate_to(s: &mut AppState, page: NavPage, tx: &mut Tx) {
    let changed = s.active_page != page;
    if changed {
        s.active_page = page;
        tx.instant();
    }
    on_enter_page(s, page);
}

/// Memicu pemuatan data awal ketika suatu halaman aktif atau baru dibuka.
pub fn on_enter_page(s: &mut AppState, page: NavPage) {
    match page {
        NavPage::Kasir => kasir::on_enter(s),
        NavPage::Riwayat => riwayat::on_enter(s),
        NavPage::Layanan => layanan::on_enter(s),
        NavPage::Stok => stok::on_enter(s),
        NavPage::Laporan => laporan::on_enter(s),
        NavPage::Pengaturan => pengaturan::on_enter(s),
    }
}

/// Merender halaman yang sedang aktif sesuai `s.active_page`.
pub fn render_active_page(
    s: &AppState,
    cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    match s.active_page {
        NavPage::Kasir => kasir::view(s, cx, t, k, overlays),
        NavPage::Riwayat => riwayat::view(s, cx, t, k, overlays),
        NavPage::Layanan => layanan::view(s, cx, t, k, overlays),
        NavPage::Stok => stok::view(s, cx, t, k, overlays),
        NavPage::Laporan => laporan::view(s, cx, t, k, overlays),
        NavPage::Pengaturan => pengaturan::view(s, cx, t, k, overlays),
    }
}

/// Menangani pintasan keyboard global dari footer sidebar dan meneruskan event ke halaman aktif.
pub fn handle_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let no_mods = !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && !ev.mods.shift;
    let ctrl_only = (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt && !ev.mods.shift;

    // `/` (saat tidak mengetik di input teks) atau `F2` -> fokus cari layanan di Kasir.
    let is_slash = !tx.text_focused()
        && !ev.mods.ctrl
        && !ev.mods.cmd
        && !ev.mods.alt
        && matches!(&ev.key, Key::Text(ch) if ch == "/");
    let is_f2 = no_mods && ev.key == Key::Function(2);
    if is_slash || is_f2 {
        let switched = s.active_page != NavPage::Kasir;
        if switched {
            navigate_to(s, NavPage::Kasir, tx);
        }
        return kasir::on_shortcut_cari_layanan(s, tx) || switched;
    }

    // `Ctrl+Enter` -> bayar cepat di Kasir.
    if ctrl_only && ev.key == Key::Enter && s.active_page == NavPage::Kasir {
        return kasir::on_shortcut_bayar_cepat(s, tx);
    }

    match s.active_page {
        NavPage::Kasir => kasir::handle_key(s, ev, tx),
        NavPage::Riwayat => riwayat::handle_key(s, ev, tx),
        NavPage::Layanan => layanan::handle_key(s, ev, tx),
        NavPage::Stok => stok::handle_key(s, ev, tx),
        NavPage::Laporan => laporan::handle_key(s, ev, tx),
        NavPage::Pengaturan => pengaturan::handle_key(s, ev, tx),
    }
}

pub(crate) fn body_style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

pub(crate) fn page_header(title: &str, subtitle: &str, t: &ThemeTokens) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(
            text(title)
                .font(body_style(24.0, 700.0))
                .color(t.text_primary),
        )
        .child(
            text(subtitle)
                .font(body_style(14.0, 400.0))
                .color(t.text_secondary)
                .wrap(),
        )
}

pub(crate) fn section_card(t: &ThemeTokens, _k: &Kit) -> El {
    col()
        .w_full()
        .padding(20.0)
        .gap(16.0)
        .radius(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
}

pub(crate) fn placeholder_callout(_t: &ThemeTokens, k: &Kit, detail: &str) -> El {
    Callout::new()
        .variant(CalloutVariant::Info)
        .title("Kerangka UI Fase 1")
        .description(detail)
        .build(k)
}

pub(crate) fn info_row(label: &str, value: &str, t: &ThemeTokens) -> El {
    row()
        .w_full()
        .justify_between()
        .items_center()
        .py(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            text(label)
                .font(body_style(13.5, 500.0))
                .color(t.text_secondary),
        )
        .child(
            text(value)
                .font(body_style(13.5, 600.0))
                .color(t.text_primary),
        )
}

pub(crate) fn summary_tile(title: &str, value: &str, hint: &str, t: &ThemeTokens) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .padding(16.0)
        .gap(6.0)
        .radius(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
        .child(
            text(title)
                .font(body_style(12.5, 600.0))
                .color(t.text_muted),
        )
        .child(
            text(value)
                .font(body_style(20.0, 700.0))
                .color(t.text_primary),
        )
        .child(
            text(hint)
                .font(body_style(12.0, 400.0))
                .color(t.text_secondary),
        )
}

pub fn accent_swatch_dot(color: Color) -> El {
    el().size(10.0, 10.0).radius(2.0).fill(color)
}
