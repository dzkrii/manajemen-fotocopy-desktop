//! Modul halaman aplikasi dan dispatcher navigasi.

pub mod home;
pub mod kasir;
pub mod laporan;
pub mod layanan;
pub mod pengaturan;
pub mod riwayat;
pub mod stok;

use rune::{Color, Cx, El, Icon, Key, KeyEvent, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::icons;
use crate::theme::ThemeTokens;
use crate::{AppState, Screen};

/// Halaman navigasi utama aplikasi.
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

/// Kembali ke layar beranda tanpa memicu pemuatan data halaman.
pub fn navigate_home(s: &mut AppState, tx: &mut Tx) {
    if s.screen != Screen::Home {
        s.screen = Screen::Home;
        tx.instant();
    }
}

/// Berpindah ke halaman `page` dan memicu pemuatan data awal halaman terkait bila terhubung ke backend.
pub fn navigate_to(s: &mut AppState, page: NavPage, tx: &mut Tx) {
    let changed = s.screen != Screen::Page || s.active_page != page;
    s.screen = Screen::Page;
    s.active_page = page;
    if changed {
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

fn has_open_modal_or_popup(s: &AppState) -> bool {
    s.kasir.confirm_clear_open
        || s.kasir.cart.last_success.is_some()
        || s.riwayat.detail_open
        || s.riwayat.void_target.is_some()
        || s.riwayat.date_from.is_picker_open()
        || s.riwayat.date_to.is_picker_open()
        || s.riwayat.status_select.is_open()
        || s.layanan.modal_open
        || s.layanan.delete_target.is_some()
        || s.layanan.usage_select_open.is_some()
        || s.layanan.form_select_open.is_some()
        || s.stok.item_modal_open
        || s.stok.move_modal_open
        || s.stok.history_modal_open
        || s.stok.delete_target.is_some()
        || s.laporan.from_field.is_picker_open()
        || s.laporan.to_field.is_picker_open()
        || s.laporan.daily_field.is_picker_open()
        || s.pengaturan.confirm_import_open
        || s.update.dialog_open
        || s.impor.open
}

fn number_shortcut_page(key: &Key) -> Option<NavPage> {
    let idx = match key {
        Key::Text(ch) => match ch.as_str() {
            "1" => 0,
            "2" => 1,
            "3" => 2,
            "4" => 3,
            "5" => 4,
            "6" => 5,
            _ => return None,
        },
        _ => return None,
    };
    NavPage::ALL.get(idx).copied()
}

/// Menangani pintasan keyboard global, navigasi beranda, serta meneruskan event ke halaman aktif.
pub fn handle_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let no_mods = !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && !ev.mods.shift;
    let ctrl_only = (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt && !ev.mods.shift;
    let alt_only = ev.mods.alt && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.shift;

    // `/` (saat tidak mengetik di input teks) atau `F2` -> fokus cari layanan di Kasir.
    let is_slash = !tx.text_focused()
        && !ev.mods.ctrl
        && !ev.mods.cmd
        && !ev.mods.alt
        && matches!(&ev.key, Key::Text(ch) if ch == "/");
    let is_f2 = no_mods && ev.key == Key::Function(2);
    if (is_slash || is_f2) && !has_open_modal_or_popup(s) {
        let switched = s.screen != Screen::Page || s.active_page != NavPage::Kasir;
        if switched {
            navigate_to(s, NavPage::Kasir, tx);
        }
        return kasir::on_shortcut_cari_layanan(s, tx) || switched;
    }

    // `Ctrl+Enter` -> bayar cepat di Kasir.
    if ctrl_only
        && ev.key == Key::Enter
        && s.screen == Screen::Page
        && s.active_page == NavPage::Kasir
    {
        return kasir::on_shortcut_bayar_cepat(s, tx);
    }

    // `Alt+Home` -> kembali ke beranda; `Alt+1..6` -> buka halaman ke-n langsung.
    if alt_only && !has_open_modal_or_popup(s) {
        if ev.key == Key::Home {
            navigate_home(s, tx);
            return true;
        }
        if let Some(page) = number_shortcut_page(&ev.key) {
            navigate_to(s, page, tx);
            return true;
        }
    }

    match s.screen {
        Screen::Home => {
            if no_mods
                && !tx.text_focused()
                && let Some(page) = number_shortcut_page(&ev.key)
            {
                navigate_to(s, page, tx);
                return true;
            }
            home::handle_key(s, ev, tx)
        }
        Screen::Page => {
            let handled = match s.active_page {
                NavPage::Kasir => kasir::handle_key(s, ev, tx),
                NavPage::Riwayat => riwayat::handle_key(s, ev, tx),
                NavPage::Layanan => layanan::handle_key(s, ev, tx),
                NavPage::Stok => stok::handle_key(s, ev, tx),
                NavPage::Laporan => laporan::handle_key(s, ev, tx),
                NavPage::Pengaturan => pengaturan::handle_key(s, ev, tx),
            };
            if handled {
                return true;
            }
            if no_mods
                && ev.key == Key::Escape
                && !tx.text_focused()
                && !has_open_modal_or_popup(s)
            {
                navigate_home(s, tx);
                return true;
            }
            false
        }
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

pub(crate) fn info_row(label: &str, value: &str, t: &ThemeTokens) -> El {
    row()
        .w_full()
        .justify_between()
        .items_center()
        .py(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            text(label)
                .font(body_style(13.0, 500.0))
                .color(t.text_secondary),
        )
        .child(
            text(value)
                .font(body_style(13.0, 600.0))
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
                .font(body_style(13.0, 600.0))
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
