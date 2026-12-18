//! Layar beranda peluncur aplikasi ala Odoo dan top bar navigasi halaman.

use rune::{Cx, El, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, el, icon, row, spacer, text};

use crate::pages::{NavPage, navigate_home, navigate_to};
use crate::theme::ThemeTokens;
use crate::{AppState, icons, kbd_chip};

const TILE_WIDTH: f32 = 112.0;
const TILE_HEIGHT: f32 = 112.0;
const TILE_GAP: f32 = 16.0;

/// Menentukan jumlah kolom grid beranda agar baris selalu simetris di berbagai lebar jendela.
pub(crate) fn home_grid_cols(win_w: f32) -> usize {
    if win_w >= 880.0 {
        6
    } else if win_w >= 420.0 {
        3
    } else {
        2
    }
}

fn app_tile(idx: usize, page: NavPage, cols: usize, t: &ThemeTokens) -> El {
    let key = format!("home-{}", page.slug());
    col()
        .key(key)
        .role("button")
        .label(page.label())
        .size(TILE_WIDTH, TILE_HEIGHT)
        .padding(10.0)
        .gap(10.0)
        .center()
        .radius(16.0)
        .fill(t.bg_surface)
        .hover_fill(t.bg_hover)
        .press_fill(t.bg_active)
        .border(1.0, t.border)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.focus_ring)
        .focus_ring_radius(16.0)
        .on_press(move |s: &mut AppState, tx: &mut Tx| {
            navigate_to(s, page, tx);
        })
        .on_key(move |_s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.shift {
                return false;
            }
            let total = NavPage::ALL.len();
            let target = match ev.key {
                Key::Right => Some((idx + 1) % total),
                Key::Left => Some((idx + total - 1) % total),
                Key::Down => {
                    let next = idx + cols;
                    (next < total).then_some(next)
                }
                Key::Up => idx.checked_sub(cols),
                Key::Home => Some(0),
                Key::End => Some(total - 1),
                _ => None,
            };
            if let Some(next_idx) = target {
                tx.focus(format!("home-{}", NavPage::ALL[next_idx].slug()), true);
                true
            } else {
                false
            }
        })
        .child(icon(page.icon(), 40.0).color(t.accent))
        .child(
            text(page.label())
                .font(TextStyle::new(13.5, 600.0))
                .color(t.text_primary),
        )
}

fn shortcut_hint_group(items: impl IntoIterator<Item = El>) -> El {
    row().gap(5.0).items_center().children(items)
}

fn shortcut_text(label: &str, t: &ThemeTokens) -> El {
    text(label)
        .font(TextStyle::new(12.0, 400.0))
        .color(t.text_muted)
}

/// Merender layar beranda peluncur aplikasi berikon besar.
pub fn view(s: &AppState, cx: &mut Cx<AppState>, t: &ThemeTokens) -> El {
    let (win_w, win_h) = cx.window_size();
    let cols = home_grid_cols(win_w);
    let pad_x = if win_w < 720.0 { 16.0 } else { 32.0 };
    let grid_max_w = (cols as f32) * TILE_WIDTH + ((cols.saturating_sub(1)) as f32) * TILE_GAP + 4.0;

    let brand_header = col()
        .key("home-header")
        .w_full()
        .max_w(520.0)
        .items_center()
        .gap(10.0)
        .child(
            el().size(44.0, 44.0)
                .radius(12.0)
                .center()
                .fill(t.accent_solid)
                .child(
                    text("FC")
                        .font(TextStyle::new(16.0, 800.0))
                        .color(t.accent_contrast),
                ),
        )
        .child(
            text(&s.store_name)
                .key("home-store-name")
                .font(TextStyle::new(26.0, 700.0))
                .color(t.text_primary)
                .wrap(),
        )
        .child(
            text("Pilih modul aplikasi untuk memulai")
                .key("home-subtitle")
                .font(TextStyle::new(14.0, 400.0))
                .color(t.text_secondary)
                .wrap(),
        );

    let grid = row()
        .key("home-grid")
        .role("navigation")
        .label("Navigasi utama aplikasi")
        .w_full()
        .max_w(grid_max_w)
        .flex_wrap()
        .justify_center()
        .gap(TILE_GAP)
        .children(
            NavPage::ALL
                .into_iter()
                .enumerate()
                .map(|(idx, page)| app_tile(idx, page, cols, t)),
        );

    let shortcuts = row()
        .key("home-shortcuts")
        .flex_wrap()
        .justify_center()
        .items_center()
        .gap(16.0)
        .px(16.0)
        .py(10.0)
        .radius(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
        .child(shortcut_hint_group([
            kbd_chip("/", t),
            shortcut_text("atau", t),
            kbd_chip("F2", t),
            shortcut_text("cari layanan", t),
        ]))
        .child(shortcut_hint_group([
            kbd_chip("Ctrl+Enter", t),
            shortcut_text("bayar cepat", t),
        ]))
        .child(shortcut_hint_group([
            kbd_chip("1–6", t),
            shortcut_text("buka menu", t),
        ]));

    col()
        .key("home-screen")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .fill(t.bg_app)
        .child(
            col()
                .w_full()
                .min_h(win_h)
                .px(pad_x)
                .py(28.0)
                .center()
                .gap(28.0)
                .child(brand_header)
                .child(grid)
                .child(shortcuts),
        )
}

/// Menangani tombol panah saat berada di beranda dan belum ada ubin yang terfokus.
pub fn handle_key(_s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let no_mods = !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && !ev.mods.shift;
    if !no_mods || tx.text_focused() {
        return false;
    }
    match ev.key {
        Key::Right | Key::Down | Key::Home => {
            tx.focus("home-kasir", true);
            true
        }
        Key::Left | Key::Up | Key::End => {
            tx.focus("home-pengaturan", true);
            true
        }
        _ => false,
    }
}

/// Merender top bar tipis (~48px) di atas konten halaman aktif.
pub fn topbar(s: &AppState, win_w: f32, t: &ThemeTokens) -> El {
    let pad_x = if win_w < 720.0 { 12.0 } else { 20.0 };
    let show_switcher_labels = win_w >= 960.0;

    let home_btn = row()
        .key("topbar-home")
        .role("button")
        .label("Beranda")
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.focus_ring)
        .focus_ring_radius(8.0)
        .px(10.0)
        .py(6.0)
        .gap(7.0)
        .items_center()
        .radius(8.0)
        .fill(t.bg_subtle)
        .hover_fill(t.bg_hover)
        .press_fill(t.bg_active)
        .border(1.0, t.border)
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            navigate_home(s, tx);
        })
        .child(icon(&icons::APPS_GRID, 16.0).color(t.accent))
        .child(
            text("Beranda")
                .font(TextStyle::new(13.0, 600.0))
                .color(t.text_primary),
        );

    let breadcrumb = row()
        .key("topbar-breadcrumb")
        .gap(6.0)
        .items_center()
        .child(icon(s.active_page.icon(), 16.0).color(t.accent))
        .child(
            text(s.active_page.label())
                .font(TextStyle::new(14.0, 700.0))
                .color(t.text_primary),
        );

    let switcher = row()
        .key("topbar-switcher")
        .role("navigation")
        .label("Navigasi halaman")
        .gap(4.0)
        .items_center()
        .children(NavPage::ALL.into_iter().map(|page| {
            let active = s.active_page == page;
            let key = format!("nav-{}", page.slug());
            let fg = if active { t.accent } else { t.text_secondary };
            let mut btn = row()
                .key(key)
                .role("button")
                .label(page.label())
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus_ring)
                .focus_ring_radius(8.0)
                .px(if show_switcher_labels { 10.0 } else { 8.0 })
                .py(6.0)
                .gap(6.0)
                .items_center()
                .radius(8.0)
                .fill(if active { t.bg_active } else { t.bg_surface })
                .hover_fill(if active { t.bg_active } else { t.bg_hover })
                .press_fill(t.bg_active)
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    navigate_to(s, page, tx);
                })
                .child(icon(page.icon(), 15.0).color(fg));

            if active {
                btn = btn.border(1.0, t.accent_border);
            }
            if show_switcher_labels {
                btn = btn.child(
                    text(page.label())
                        .font(TextStyle::new(12.5, if active { 600.0 } else { 500.0 }))
                        .color(fg),
                );
            }
            btn
        }));

    row()
        .key("app-topbar")
        .w_full()
        .h(48.0)
        .px(pad_x)
        .gap(10.0)
        .items_center()
        .fill(t.bg_surface)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(home_btn)
        .child(icon(&icons::CHEVRON_RIGHT, 14.0).color(t.text_muted))
        .child(breadcrumb)
        .child(spacer())
        .child(switcher)
}
