//! Kerangka aplikasi desktop Manajemen Fotocopy berbasis Rune.

#![forbid(unsafe_code)]

pub mod backend;
pub mod charts;
pub mod format;
pub mod host;
pub mod icons;
pub mod pages;
pub mod theme;

use rune::{AppSpec, Cx, El, ScrollSpec, TextStyle, Tx, col, el, icon, row, spacer, text};

use crate::pages::{AppState, NavPage, render_active_page};
use crate::theme::{ThemeId, ThemePreference, ThemeTokens, theme_tokens};

fn kbd_chip(label: &str, t: &ThemeTokens) -> El {
    el().px(5.0)
        .py(2.0)
        .radius(4.0)
        .fill(t.bg_subtle)
        .border(1.0, t.border)
        .child(
            text(label)
                .font(TextStyle::new(11.0, 600.0))
                .color(t.text_secondary),
        )
}

fn nav_button(page: NavPage, active: bool, t: &ThemeTokens) -> El {
    let key = format!("nav-{}", page.slug());
    let fg = if active { t.accent } else { t.text_secondary };
    row()
        .key(key)
        .role("button")
        .label(page.label())
        .focusable(true)
        .press_on_return()
        .w_full()
        .px(12.0)
        .py(9.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .fill(if active { t.bg_active } else { t.bg_surface })
        .hover_fill(if active { t.bg_active } else { t.bg_hover })
        .press_fill(t.bg_active)
        .on_press(move |s: &mut AppState, tx: &mut Tx| {
            s.active_page = page;
            tx.instant();
        })
        .child(icon(page.icon(), 18.0).color(fg))
        .child(
            text(page.label())
                .font(TextStyle::new(13.5, if active { 600.0 } else { 500.0 }))
                .color(fg),
        )
}

fn sidebar(s: &AppState, t: &ThemeTokens) -> El {
    let brand = row()
        .w_full()
        .padding(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            el().size(34.0, 34.0)
                .radius(8.0)
                .center()
                .fill(t.accent_solid)
                .child(
                    text("FC")
                        .font(TextStyle::new(13.5, 800.0))
                        .color(t.accent_contrast),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(&s.store_name)
                        .font(TextStyle::new(13.5, 700.0))
                        .color(t.text_primary)
                        .truncate(),
                )
                .child(
                    text("Kerangka UI Rune")
                        .font(TextStyle::new(11.0, 400.0))
                        .color(t.text_muted),
                ),
        );

    let nav_list = col()
        .key("nav-list")
        .role("navigation")
        .label("Navigasi utama")
        .w_full()
        .padding(12.0)
        .gap(4.0)
        .children(
            NavPage::ALL
                .into_iter()
                .map(|page| nav_button(page, s.active_page == page, t)),
        );

    let footer = col()
        .w_full()
        .padding(14.0)
        .gap(6.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .child(
            row()
                .gap(4.0)
                .items_center()
                .child(kbd_chip("/", t))
                .child(
                    text("atau")
                        .font(TextStyle::new(11.0, 400.0))
                        .color(t.text_muted),
                )
                .child(kbd_chip("F2", t))
                .child(
                    text("cari layanan")
                        .font(TextStyle::new(11.0, 400.0))
                        .color(t.text_muted),
                ),
        )
        .child(
            row()
                .gap(4.0)
                .items_center()
                .child(kbd_chip("Ctrl+Enter", t))
                .child(
                    text("bayar cepat")
                        .font(TextStyle::new(11.0, 400.0))
                        .color(t.text_muted),
                ),
        );

    col()
        .key("sidebar")
        .w(232.0)
        .h_full()
        .fill(t.bg_surface)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
        .child(brand)
        .child(nav_list)
        .child(spacer())
        .child(footer)
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let cx_dark = cx.system_dark();
    let theme_id = s.resolved_theme_id(cx_dark);
    let tokens = theme_tokens(theme_id);
    let kit = tokens.to_kit();

    let content = col()
        .key("main-content")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(32.0)
        .py(28.0)
        .fill(tokens.bg_app)
        .child(render_active_page(s, cx_dark, &tokens, &kit));

    row()
        .key("app-shell")
        .w_full()
        .h_full()
        .fill(tokens.bg_app)
        .child(sidebar(s, &tokens))
        .child(content)
}

pub fn app_spec() -> AppSpec<AppState> {
    AppSpec {
        scenes: &[
            ("terang", |s| {
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("krem", |s| {
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Krem);
            }),
            ("gelap", |s| {
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Gelap);
            }),
            ("malam", |s| {
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Malam);
            }),
            ("kasir", |s| {
                s.active_page = NavPage::Kasir;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("laporan", |s| {
                s.active_page = NavPage::Laporan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
        ],
        ..AppSpec::new(
            "Manajemen Fotocopy",
            (1160.0, 760.0),
            AppState::default,
            view,
        )
    }
}

pub fn run() {
    rune::run(app_spec());
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn sidebar_switches_all_pages() {
        let mut rt = Runtime::new(AppState::default(), view, (1160.0, 760.0), Env::default())
            .strict_keys(true);
        rt.frame(0.0);
        assert_eq!(rt.state.active_page, NavPage::Kasir);

        for page in NavPage::ALL {
            let key = format!("nav-{}", page.slug());
            let (x, y) = rt.find(&key).expect("nav button should exist");
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.state.active_page, page);
        }
    }

    #[test]
    fn settings_theme_selector_switches_themes() {
        let state = AppState {
            active_page: NavPage::Pengaturan,
            ..Default::default()
        };
        let mut rt = Runtime::new(state, view, (1160.0, 760.0), Env::default()).strict_keys(true);
        rt.frame(0.0);

        for (key, expected) in [
            ("theme-opt-terang", ThemePreference::Theme(ThemeId::Terang)),
            ("theme-opt-krem", ThemePreference::Theme(ThemeId::Krem)),
            ("theme-opt-gelap", ThemePreference::Theme(ThemeId::Gelap)),
            ("theme-opt-malam", ThemePreference::Theme(ThemeId::Malam)),
            ("theme-opt-sistem", ThemePreference::Sistem),
        ] {
            let (x, y) = rt.find(key).expect("theme card should exist");
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.state.theme_pref, expected);
        }
    }
}
