//! Layar beranda peluncur aplikasi ala Odoo dan top bar navigasi halaman.

use std::f32::consts::FRAC_PI_4;

use rune::{
    Color, Cx, El, Icon, Key, KeyEvent, ScrollSpec, Shadow, TextStyle, Tx, col, el, icon, row,
    spacer, text,
};

use crate::pages::{NavPage, navigate_home, navigate_to};
use crate::theme::{ModuleTilePalette, ThemeKind, ThemeTokens};
use crate::{AppState, icons, kbd_chip, update_ui};

const ICON_BOX_SIZE: f32 = 68.0;
const ICON_BOX_RADIUS: f32 = 18.0;
const TILE_ICON_SIZE: f32 = 34.0;

pub(crate) fn module_palette(page: NavPage, t: &ThemeTokens) -> ModuleTilePalette {
    match page {
        NavPage::Kasir => t.modules.kasir,
        NavPage::Riwayat => t.modules.riwayat,
        NavPage::Layanan => t.modules.layanan,
        NavPage::Stok => t.modules.stok,
        NavPage::Laporan => t.modules.laporan,
        NavPage::Pengaturan => t.modules.pengaturan,
    }
}

fn module_tile_icon(page: NavPage) -> &'static Icon {
    match page {
        NavPage::Kasir => &icons::TILE_CASHIER,
        NavPage::Riwayat => &icons::TILE_HISTORY,
        NavPage::Layanan => &icons::TILE_SERVICES,
        NavPage::Stok => &icons::TILE_STOCK,
        NavPage::Laporan => &icons::TILE_REPORT,
        NavPage::Pengaturan => &icons::TILE_SETTINGS,
    }
}

fn module_icon_box(page: NavPage, t: &ThemeTokens) -> El {
    let mp = module_palette(page, t);
    let edge_alpha = if t.kind == ThemeKind::Dark { 0.14 } else { 0.24 };
    el().key(format!("home-{}-icon-box", page.slug()))
        .size(ICON_BOX_SIZE, ICON_BOX_SIZE)
        .radius(ICON_BOX_RADIUS)
        .continuous_corners()
        .center()
        .fill(mp.tile_bottom)
        .linear_gradient(3.0 * FRAC_PI_4, [(0.0, mp.tile_top), (1.0, mp.tile_bottom)])
        .border(1.0, Color::WHITE.alpha(edge_alpha))
        .box_shadow(Shadow {
            x: 0.0,
            y: 1.5,
            blur: 0.0,
            spread: 0.0,
            color: Color::WHITE.alpha(0.24),
            inset: true,
        })
        .box_shadow(Shadow {
            x: 0.0,
            y: 5.0,
            blur: 12.0,
            spread: -1.0,
            color: mp.shadow,
            inset: false,
        })
        .child(icon(module_tile_icon(page), TILE_ICON_SIZE).color(Color::WHITE))
}

const TILE_WIDTH: f32 = 160.0;
const TILE_HEIGHT: f32 = 166.0;
const TILE_GAP: f32 = 16.0;

pub(crate) fn module_description(page: NavPage) -> &'static str {
    match page {
        NavPage::Kasir => "Transaksi & pembayaran",
        NavPage::Riwayat => "Transaksi sebelumnya",
        NavPage::Layanan => "Daftar harga layanan",
        NavPage::Stok => "Bahan & persediaan",
        NavPage::Laporan => "Omzet & statistik",
        NavPage::Pengaturan => "Toko, tema & cadangan",
    }
}

/// Menentukan jumlah kolom grid beranda agar baris selalu simetris di berbagai lebar jendela.
pub(crate) fn home_grid_cols(win_w: f32) -> usize {
    if win_w >= 1104.0 {
        6
    } else if win_w >= 560.0 {
        3
    } else {
        2
    }
}

fn app_tile(idx: usize, page: NavPage, cols: usize, t: &ThemeTokens) -> El {
    let mp = module_palette(page, t);
    let is_dark = t.kind == ThemeKind::Dark;
    let card_fill = if is_dark { t.bg_subtle } else { t.bg_surface };
    let card_hover = if is_dark { t.bg_hover } else { t.bg_surface.mix(mp.accent, 0.025) };
    let card_border = if is_dark { t.border_strong } else { t.border };
    let card_shadow = if is_dark {
        Color::BLACK.alpha(0.32)
    } else {
        Color::srgb(0x0f172a).alpha(0.06)
    };
    let key = format!("home-{}", page.slug());

    col()
        .key(key)
        .role("button")
        .label(page.label())
        .size(TILE_WIDTH, TILE_HEIGHT)
        .px(12.0)
        .py(16.0)
        .gap(13.0)
        .center()
        .radius(16.0)
        .continuous_corners()
        .fill(card_fill)
        .hover_fill(card_hover)
        .press_fill(t.bg_active)
        .border(1.0, card_border)
        .hover_border(mp.accent)
        .press_border(mp.accent)
        .box_shadow(Shadow {
            x: 0.0,
            y: 2.0,
            blur: 10.0,
            spread: 0.0,
            color: card_shadow,
            inset: false,
        })
        .hover_group()
        .hover_scale(1.02)
        .press_scale(0.975)
        .press_offset(0.0, 1.0)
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
        .child(module_icon_box(page, t).group_scale(1.05))
        .child(
            col()
                .w_full()
                .items_center()
                .gap(4.0)
                .child(
                    text(page.label())
                        .font(TextStyle::new(14.5, 600.0))
                        .color(t.text_primary),
                )
                .child(
                    text(module_description(page))
                        .key(format!("home-{}-desc", page.slug()))
                        .font(TextStyle::new(11.5, 400.0))
                        .color(t.text_muted),
                ),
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

    let is_dark = t.kind == ThemeKind::Dark;
    let glow_rx = (win_w * 0.46).clamp(340.0, 720.0);
    let glow_ry = (win_h * 0.44).clamp(260.0, 460.0);
    let (glow_inner, glow_mid, glow_outer) = if is_dark {
        (
            Color::srgb(0x2563eb).alpha(0.10),
            Color::srgb(0x0d9488).alpha(0.045),
            Color::srgb(0x2563eb).alpha(0.015),
        )
    } else {
        (
            Color::WHITE.alpha(0.55),
            Color::WHITE.alpha(0.24),
            Color::WHITE.alpha(0.06),
        )
    };

    let brand_header = col()
        .key("home-header")
        .w_full()
        .max_w(520.0)
        .items_center()
        .gap(10.0)
        .child(
            el().size(48.0, 48.0)
                .radius(14.0)
                .continuous_corners()
                .center()
                .fill(Color::srgb(0x1d4ed8))
                .linear_gradient(
                    3.0 * FRAC_PI_4,
                    [
                        (0.0, Color::srgb(0x3b82f6)),
                        (1.0, Color::srgb(0x1d4ed8)),
                    ],
                )
                .border(1.0, Color::WHITE.alpha(if is_dark { 0.16 } else { 0.24 }))
                .box_shadow(Shadow {
                    x: 0.0,
                    y: 1.5,
                    blur: 0.0,
                    spread: 0.0,
                    color: Color::WHITE.alpha(0.24),
                    inset: true,
                })
                .box_shadow(Shadow {
                    x: 0.0,
                    y: 4.0,
                    blur: 12.0,
                    spread: -1.0,
                    color: Color::srgb(0x1d4ed8).alpha(if is_dark { 0.42 } else { 0.26 }),
                    inset: false,
                })
                .child(
                    text("FC")
                        .font(TextStyle::new(17.0, 800.0))
                        .color(Color::WHITE),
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
        .fill(if is_dark { t.bg_subtle } else { t.bg_surface })
        .border(1.0, if is_dark { t.border_strong } else { t.border })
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

    let mut home_inner = col()
        .w_full()
        .min_h(win_h)
        .px(pad_x)
        .py(28.0)
        .center()
        .gap(28.0)
        .child(brand_header);

    if let Some(banner) = update_ui::home_update_banner(s, t) {
        home_inner = home_inner.child(banner);
    }

    home_inner = home_inner.child(grid).child(shortcuts);

    col()
        .key("home-screen")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .fill(t.bg_app)
        .radial_gradient(
            [0.5, 0.49],
            [glow_rx, glow_ry],
            [
                (0.0, glow_inner),
                (0.38, glow_mid),
                (0.72, glow_outer),
                (1.0, Color::TRANSPARENT),
            ],
        )
        .child(home_inner)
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

    let active_mp = module_palette(s.active_page, t);
    let breadcrumb = row()
        .key("topbar-breadcrumb")
        .gap(6.0)
        .items_center()
        .child(icon(s.active_page.icon(), 16.0).color(active_mp.accent))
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
            let mp = module_palette(page, t);
            let key = format!("nav-{}", page.slug());
            let fg = if active { mp.accent } else { t.text_secondary };
            let fill = if active { mp.accent_soft } else { t.bg_surface };
            let hover_fill = if active { mp.accent_soft } else { t.bg_hover };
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
                .fill(fill)
                .hover_fill(hover_fill)
                .press_fill(t.bg_active)
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    navigate_to(s, page, tx);
                })
                .child(icon(page.icon(), 15.0).color(fg));

            if active {
                btn = btn.border(1.0, mp.accent_border);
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

    let mut bar = row()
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
        .child(spacer());

    if let Some(pill) = update_ui::topbar_update_pill(s, t) {
        bar = bar.child(pill);
    }

    bar.child(switcher)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use rune::{Env, Runtime};

    use super::*;
    use crate::theme::{ThemeId, ThemePreference, theme_tokens};
    use crate::{Screen, view};

    #[test]
    fn enam_ubin_beranda_dan_deskripsi_ter_render_di_lebar_640_900_1920() {
        assert_eq!(home_grid_cols(640.0), 3);
        assert_eq!(home_grid_cols(900.0), 3);
        assert_eq!(home_grid_cols(1920.0), 6);

        for theme in [ThemeId::Terang, ThemeId::Gelap] {
            for (w, h) in [(640.0, 620.0), (900.0, 680.0), (1920.0, 1080.0)] {
                let state = AppState {
                    screen: Screen::Home,
                    theme_pref: ThemePreference::Theme(theme),
                    store_name: "Fotocopy Berkah Jaya".to_string(),
                    ..Default::default()
                };
                let mut rt = Runtime::new(state, view, (w, h), Env::default()).strict_keys(true);
                rt.frame(0.0);

                assert!(rt.find("home-screen").is_some());
                assert!(rt.find("home-grid").is_some());
                let tree = rt.accessibility_json().to_string();

                for page in NavPage::ALL {
                    let slug = page.slug();
                    assert!(
                        rt.find(&format!("home-{slug}")).is_some(),
                        "ubin home-{slug} harus tampil pada {w}x{h} ({theme:?})"
                    );
                    assert!(
                        rt.find(&format!("home-{slug}-icon-box")).is_some(),
                        "kotak ikon home-{slug}-icon-box harus tampil pada {w}x{h} ({theme:?})"
                    );
                    assert!(
                        rt.find(&format!("home-{slug}-desc")).is_some(),
                        "deskripsi home-{slug}-desc harus tampil pada {w}x{h} ({theme:?})"
                    );
                    assert!(tree.contains(page.label()));
                    assert!(tree.contains(module_description(page)));
                }
            }
        }
    }

    #[test]
    fn enam_modul_memiliki_identitas_warna_berbeda() {
        let t = theme_tokens(ThemeId::Gelap);
        let distinct_tops: HashSet<[u32; 3]> = NavPage::ALL
            .into_iter()
            .map(|page| {
                let mp = module_palette(page, &t);
                [
                    mp.tile_top.r.to_bits(),
                    mp.tile_top.g.to_bits(),
                    mp.tile_top.b.to_bits(),
                ]
            })
            .collect();
        assert_eq!(distinct_tops.len(), NavPage::ALL.len());
    }

    #[test]
    #[ignore = "jalankan manual untuk menghasilkan tangkapan layar beranda v2"]
    fn render_beranda_v2_screenshots() {
        let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/rune-spike/beranda-v2");
        std::fs::create_dir_all(&out_dir).unwrap();

        let render_snap = |filename: &str, size: (u32, u32), scene: Option<&str>, setup: fn(&mut AppState)| {
            let mut state = AppState {
                store_name: "Fotocopy Berkah Jaya".to_string(),
                ..Default::default()
            };
            setup(&mut state);
            let path = out_dir.join(filename);
            let mut spec = crate::app_spec();
            type SceneEntry = (&'static str, fn(&mut AppState));
            let custom_scenes: &[SceneEntry] = &[
                ("gelap-hover-fokus", |s| {
                    s.screen = Screen::Home;
                    s.theme_pref = ThemePreference::Theme(ThemeId::Gelap);
                    rune::scene_hover("home-layanan");
                    rune::scene_focus("home-kasir", true);
                }),
                ("terang-hover-fokus", |s| {
                    s.screen = Screen::Home;
                    s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
                    rune::scene_hover("home-layanan");
                    rune::scene_focus("home-kasir", true);
                }),
            ];
            if scene.is_some() {
                spec.scenes = custom_scenes;
            }
            let mut args = vec![
                "--snap".to_string(),
                path.to_string_lossy().into_owned(),
                "--size".to_string(),
                format!("{}x{}", size.0, size.1),
            ];
            if let Some(sc) = scene {
                args.push("--scene".to_string());
                args.push(sc.to_string());
                args.push("--at".to_string());
                args.push("0.3".to_string());
            }
            rune::App::new(spec)
                .with_state(state)
                .args(args)
                .run();
        };

        render_snap("beranda-gelap-1920.png", (1920, 1080), None, |s| {
            s.screen = Screen::Home;
            s.theme_pref = ThemePreference::Theme(ThemeId::Gelap);
        });
        render_snap("beranda-terang-1920.png", (1920, 1080), None, |s| {
            s.screen = Screen::Home;
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
        });
        render_snap("beranda-gelap-700.png", (700, 760), None, |s| {
            s.screen = Screen::Home;
            s.theme_pref = ThemePreference::Theme(ThemeId::Gelap);
        });
        render_snap("beranda-terang-700.png", (700, 760), None, |s| {
            s.screen = Screen::Home;
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
        });
        render_snap(
            "beranda-gelap-hover-fokus-1920.png",
            (1920, 1080),
            Some("gelap-hover-fokus"),
            |_| {},
        );
        render_snap(
            "beranda-terang-hover-fokus-1920.png",
            (1920, 1080),
            Some("terang-hover-fokus"),
            |_| {},
        );
        render_snap("topbar-kasir-gelap-1280.png", (1280, 760), None, |s| {
            s.screen = Screen::Page;
            s.active_page = NavPage::Kasir;
            s.theme_pref = ThemePreference::Theme(ThemeId::Gelap);
        });
        render_snap("topbar-layanan-terang-1280.png", (1280, 760), None, |s| {
            s.screen = Screen::Page;
            s.active_page = NavPage::Layanan;
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
        });
    }
}
