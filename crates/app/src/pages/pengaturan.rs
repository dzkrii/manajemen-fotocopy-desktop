//! Halaman Pengaturan dan komponen `ThemeSelectorCard` (porting SvelteKit).

use rune::tok::motion;
use rune::{ColorScheme, Cx, El, KeyEvent, Tx, col, el, icon, row, spacer, text};
use rune_kit::{Badge, BadgeVariant, Kit};

use crate::AppState;
use crate::icons;
use crate::pages::{body_style, info_row, page_header, placeholder_callout, section_card};
use crate::theme::{
    DEFAULT_DARK_THEME, DEFAULT_LIGHT_THEME, ThemeDefinition, ThemeKind, ThemePreference,
    ThemePreviewPalette, ThemeTokens, get_theme_definition, get_themes_by_kind,
};

/// Sub-state khusus halaman Pengaturan.
#[derive(Debug, Default)]
pub struct PengaturanState {}

/// Memuat data awal Pengaturan saat halaman dibuka.
pub fn on_enter(_s: &mut AppState) {}

/// Menangani event keyboard di halaman Pengaturan.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

fn select_theme(s: &mut AppState, pref: ThemePreference, tx: &mut Tx) {
    s.theme_pref = pref;
    let scheme = match pref {
        ThemePreference::Sistem => ColorScheme::System,
        ThemePreference::Theme(id) => match get_theme_definition(id).kind {
            ThemeKind::Light => ColorScheme::Light,
            ThemeKind::Dark => ColorScheme::Dark,
        },
    };
    tx.set_color_scheme(scheme);
    tx.color_motion(motion::CALM);
}

fn radio_mark(selected: bool, t: &ThemeTokens) -> El {
    let ring = el()
        .size(16.0, 16.0)
        .radius(8.0)
        .center()
        .fill(if selected { t.accent_soft } else { t.bg_surface })
        .border(1.5, if selected { t.accent } else { t.border_strong });

    if selected {
        ring.child(el().size(8.0, 8.0).radius(4.0).fill(t.accent))
    } else {
        ring
    }
}

fn mini_swatch_card(p: ThemePreviewPalette) -> El {
    col()
        .w_full()
        .h_full()
        .padding(5.0)
        .gap(4.0)
        .radius(4.0)
        .fill(p.bg_surface)
        .border(1.0, p.border)
        .child(el().w(24.0).h(3.0).radius(1.5).fill(p.text_primary))
        .child(el().w(16.0).h(2.5).radius(1.5).fill(p.text_muted))
        .child(spacer())
        .child(el().w(14.0).h(4.0).radius(2.0).fill(p.accent))
}

fn system_swatch(
    terang: ThemePreviewPalette,
    gelap: ThemePreviewPalette,
    t: &ThemeTokens,
) -> El {
    row()
        .w(88.0)
        .h(56.0)
        .radius(6.0)
        .clip_rounded(6.0)
        .border(1.0, t.border_strong)
        .child(
            col()
                .w_frac(0.5)
                .h_full()
                .padding(5.0)
                .fill(terang.bg_app)
                .child(mini_swatch_card(terang)),
        )
        .child(
            col()
                .w_frac(0.5)
                .h_full()
                .padding(5.0)
                .fill(gelap.bg_app)
                .child(mini_swatch_card(gelap)),
        )
}

fn theme_swatch(p: ThemePreviewPalette) -> El {
    row()
        .w_full()
        .h(68.0)
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(p.bg_app)
        .border(1.0, p.border)
        .child(
            col()
                .w(36.0)
                .h_full()
                .padding(6.0)
                .gap(4.0)
                .fill(p.bg_surface)
                .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
                .child(el().size(8.0, 8.0).radius(2.0).fill(p.accent))
                .child(el().w_full().h(4.0).radius(2.0).fill(p.accent))
                .child(el().w(18.0).h(4.0).radius(2.0).fill(p.text_muted)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .padding(6.0)
                .justify_between()
                .child(
                    col()
                        .w_full()
                        .padding(6.0)
                        .gap(4.0)
                        .radius(4.0)
                        .fill(p.bg_surface)
                        .border(1.0, p.border)
                        .child(el().w(48.0).h(3.5).radius(2.0).fill(p.text_primary))
                        .child(el().w(30.0).h(3.0).radius(1.5).fill(p.text_muted)),
                )
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(el().w(26.0).h(6.0).radius(3.0).fill(p.accent))
                        .child(el().w(20.0).h(6.0).radius(3.0).fill(p.success)),
                ),
        )
}

fn theme_option_card(def: ThemeDefinition, selected: bool, t: &ThemeTokens) -> El {
    let key = format!("theme-opt-{}", def.slug);
    let id = def.id;
    col()
        .key(key)
        .role("radio")
        .label(format!("Tema {}", def.name))
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .min_w(0.0)
        .padding(12.0)
        .gap(10.0)
        .radius(8.0)
        .fill(if selected { t.bg_active } else { t.bg_subtle })
        .hover_fill(if selected { t.bg_active } else { t.bg_hover })
        .press_fill(t.bg_active)
        .border(
            if selected { 1.5 } else { 1.0 },
            if selected { t.accent } else { t.border },
        )
        .on_press(move |s: &mut AppState, tx: &mut Tx| {
            select_theme(s, ThemePreference::Theme(id), tx);
        })
        .child(theme_swatch(def.preview))
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text(def.name)
                                .font(body_style(14.0, 600.0))
                                .color(t.text_primary),
                        )
                        .child(radio_mark(selected, t)),
                )
                .child(
                    text(def.description)
                        .font(body_style(12.5, 400.0))
                        .color(t.text_muted)
                        .wrap(),
                ),
        )
}

/// Porting dari `src/lib/components/ThemeSelectorCard.svelte`.
pub fn theme_selector_card(s: &AppState, cx_dark: bool, t: &ThemeTokens, k: &Kit) -> El {
    let active_id = s.resolved_theme_id(cx_dark);
    let active_def = get_theme_definition(active_id);
    let system_dark = s.effective_system_dark(cx_dark);
    let system_target_name = if system_dark {
        get_theme_definition(DEFAULT_DARK_THEME).name
    } else {
        get_theme_definition(DEFAULT_LIGHT_THEME).name
    };

    let badge_text = if s.theme_pref == ThemePreference::Sistem {
        format!("{} (Sistem)", active_def.name)
    } else {
        active_def.name.to_string()
    };

    let light_themes = get_themes_by_kind(ThemeKind::Light);
    let dark_themes = get_themes_by_kind(ThemeKind::Dark);
    let terang_preview = get_theme_definition(DEFAULT_LIGHT_THEME).preview;
    let gelap_preview = get_theme_definition(DEFAULT_DARK_THEME).preview;
    let system_selected = s.theme_pref == ThemePreference::Sistem;

    let system_card = row()
        .key("theme-opt-sistem")
        .role("radio")
        .label("Ikuti sistem")
        .checked(system_selected)
        .focusable(true)
        .press_on_return()
        .w_full()
        .padding(12.0)
        .gap(14.0)
        .items_center()
        .radius(8.0)
        .fill(if system_selected { t.bg_active } else { t.bg_subtle })
        .hover_fill(if system_selected { t.bg_active } else { t.bg_hover })
        .press_fill(t.bg_active)
        .border(
            if system_selected { 1.5 } else { 1.0 },
            if system_selected { t.accent } else { t.border },
        )
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            select_theme(s, ThemePreference::Sistem, tx);
        })
        .child(system_swatch(terang_preview, gelap_preview, t))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            row()
                                .gap(6.0)
                                .items_center()
                                .child(icon(&icons::MONITOR, 15.0).color(t.text_primary))
                                .child(
                                    text("Ikuti sistem")
                                        .font(body_style(14.0, 600.0))
                                        .color(t.text_primary),
                                ),
                        )
                        .child(radio_mark(system_selected, t)),
                )
                .child(
                    text(format!(
                        "Otomatis menyesuaikan mode perangkat (saat ini: {system_target_name})."
                    ))
                    .font(body_style(12.5, 400.0))
                    .color(t.text_muted)
                    .wrap(),
                ),
        );

    let light_group = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(icon(&icons::SUN, 14.0).color(t.text_secondary))
                .child(
                    text("Terang")
                        .font(body_style(13.0, 600.0))
                        .color(t.text_secondary),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .children(light_themes.into_iter().map(|def| {
                    let selected = s.theme_pref == ThemePreference::Theme(def.id);
                    theme_option_card(def, selected, t)
                })),
        );

    let dark_group = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(icon(&icons::MOON, 14.0).color(t.text_secondary))
                .child(
                    text("Gelap")
                        .font(body_style(13.0, 600.0))
                        .color(t.text_secondary),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .children(dark_themes.into_iter().map(|def| {
                    let selected = s.theme_pref == ThemePreference::Theme(def.id);
                    theme_option_card(def, selected, t)
                })),
        );

    section_card(t, k)
        .key("theme-selector-card")
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(4.0)
                        .child(
                            text("Tampilan")
                                .font(body_style(17.0, 700.0))
                                .color(t.text_primary),
                        )
                        .child(
                            text("Pilih tema tampilan aplikasi. Perubahan langsung aktif tanpa memuat ulang.")
                                .font(body_style(13.5, 400.0))
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                )
                .child(
                    Badge::new(badge_text)
                        .variant(BadgeVariant::Accent)
                        .build(k),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(14.0)
                .role("radiogroup")
                .label("Tampilan")
                .child(system_card)
                .child(light_group)
                .child(dark_group),
        )
}

/// Merender halaman Pengaturan.
pub fn view(
    s: &AppState,
    cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    _overlays: &mut Vec<El>,
) -> El {
    let cx_dark = cx.system_dark();
    col()
        .key("page-pengaturan")
        .w_full()
        .max_w(860.0)
        .gap(20.0)
        .child(page_header(
            "Pengaturan",
            "Kelola tampilan aplikasi, informasi toko, dan pencadangan data.",
            t,
        ))
        .child(theme_selector_card(s, cx_dark, t, k))
        .child(
            section_card(t, k)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text("Informasi Toko")
                                .font(body_style(16.0, 700.0))
                                .color(t.text_primary),
                        )
                        .child(Badge::new("Placeholder").variant(BadgeVariant::Neutral).build(k)),
                )
                .child(info_row("Nama toko", &s.store_name, t))
                .child(info_row("Alamat", &s.store_address, t))
                .child(info_row("Nomor telepon", &s.store_phone, t))
                .child(placeholder_callout(
                    t,
                    k,
                    "Form penyimpanan pengaturan dan cadangan Google Drive akan dihubungkan ke crate fotocopy-core.",
                )),
        )
}
