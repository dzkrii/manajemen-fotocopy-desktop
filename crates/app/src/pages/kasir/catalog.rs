//! Panel kiri Etalase Kasir: pencarian, filter kategori, dan grid kartu layanan.

use std::collections::HashMap;

use fotocopy_core::services::{PriceTier as CorePriceTier, Service};
use rune::{El, Key, KeyEvent, ScrollSpec, TextEdit, TextStyle, Tx, col, el, icon, row, spacer, text};
use rune_kit::{Button, ControlSize, Kit, TextInput};

use crate::format::{
    SERVICE_CATEGORIES, ServiceCategory, category_label, format_qty, format_rupiah_i64, unit_label,
};
use crate::kasir_logic::{KasirCart, transfer_tile_matches_query};
use crate::pages::body_style;
use crate::theme::{CategoryAccent, ThemeTokens};
use crate::widgets::{EmptyState, ErrorBannerVariant, secondary_button_skin};
use crate::{AppState, app_ctx, icons};

use super::{KasirState, load_services};

pub(super) fn category_slug(cat: ServiceCategory) -> &'static str {
    match cat {
        ServiceCategory::Fotocopy => "fotocopy",
        ServiceCategory::Print => "print",
        ServiceCategory::Scan => "scan",
        ServiceCategory::Jilid => "jilid",
        ServiceCategory::Laminating => "laminating",
        ServiceCategory::Atk => "atk",
        ServiceCategory::Lainnya => "lainnya",
    }
}

pub(super) fn parse_category(slug: &str) -> ServiceCategory {
    match slug {
        "fotocopy" => ServiceCategory::Fotocopy,
        "print" => ServiceCategory::Print,
        "scan" => ServiceCategory::Scan,
        "jilid" => ServiceCategory::Jilid,
        "laminating" => ServiceCategory::Laminating,
        "atk" => ServiceCategory::Atk,
        _ => ServiceCategory::Lainnya,
    }
}

pub(super) fn category_accent(cat: ServiceCategory, t: &ThemeTokens) -> CategoryAccent {
    match cat {
        ServiceCategory::Fotocopy => t.categories.fotocopy,
        ServiceCategory::Print => t.categories.print,
        ServiceCategory::Scan => t.categories.scan,
        ServiceCategory::Jilid => t.categories.jilid,
        ServiceCategory::Laminating => t.categories.laminating,
        ServiceCategory::Atk => t.categories.atk,
        ServiceCategory::Lainnya => CategoryAccent {
            bg: t.bg_subtle,
            fg: t.text_secondary,
            border: t.border,
        },
    }
}

fn kbd_chip(label: &str, t: &ThemeTokens) -> El {
    el()
        .px(5.0)
        .py(2.0)
        .radius(4.0)
        .fill(t.bg_subtle)
        .border(1.0, t.border)
        .child(
            text(label)
                .font(TextStyle::new(11.0, 600.0))
                .color(t.text_muted),
        )
}

fn format_tier_hint(tier: &CorePriceTier, unit: &str) -> String {
    format!(
        "{}+ {}: {}",
        format_qty(Some(tier.min_qty as f64), 0),
        unit_label(unit).to_lowercase(),
        format_rupiah_i64(tier.price),
    )
}

fn active_tier_id(service: &Service, qty: i64) -> Option<String> {
    if qty <= 0 {
        return None;
    }
    service
        .tiers
        .iter()
        .filter(|tier| tier.min_qty <= qty)
        .max_by_key(|tier| tier.min_qty)
        .map(|tier| tier.id.clone())
}

fn search_row(k_state: &KasirState, filtered_count: usize, t: &ThemeTokens, k: &Kit) -> El {
    let has_query = !k_state.search_edit.text.is_empty();
    let mut input = TextInput::new(&k_state.search_edit)
        .label("Cari layanan")
        .placeholder("Cari layanan fotocopy, print, jilid…")
        .leading_icon(&icons::SEARCH)
        .leading_icon_size(15.0)
        .height(36.0)
        .width(None)
        .select_all_on_focus(true)
        .on_edit(|s: &mut AppState| &mut s.kasir.search_edit)
        .on_change(|s: &mut AppState, _| {
            s.kasir.highlighted_index = 0;
            s.kasir.clamp_highlighted_index();
        })
        .on_submit(|s: &mut AppState, _| {
            let selected = s
                .kasir
                .filtered_services()
                .get(s.kasir.highlighted_index)
                .copied()
                .cloned();
            if let Some(service) = selected {
                s.kasir.add_to_cart(service, 1.0);
            }
        })
        .on_key_preview(|s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if ev.mods.ctrl || ev.mods.cmd || ev.mods.alt {
                return false;
            }
            match ev.key {
                Key::Escape => {
                    if !s.kasir.search_edit.text.is_empty() {
                        s.kasir.search_edit = TextEdit::new("");
                        s.kasir.highlighted_index = 0;
                    } else {
                        tx.blur();
                    }
                    true
                }
                Key::Down => {
                    let len = s.kasir.filtered_services().len();
                    if len > 0 {
                        s.kasir.highlighted_index = (s.kasir.highlighted_index + 1).min(len - 1);
                    }
                    true
                }
                Key::Up => {
                    s.kasir.highlighted_index = s.kasir.highlighted_index.saturating_sub(1);
                    true
                }
                _ => false,
            }
        });

    if has_query {
        input = input
            .clear_button()
            .clear_button_label("Hapus pencarian")
            .on_action(|s: &mut AppState, tx: &mut Tx| {
                s.kasir.search_edit = TextEdit::new("");
                s.kasir.highlighted_index = 0;
                tx.focus("kasir-search", true);
            });
    } else {
        input = input.trailing(kbd_chip("/", t));
    }

    let count_text = if !k_state.loading && k_state.load_error.is_none() {
        Some(
            text(format!("{filtered_count} layanan"))
                .font(body_style(12.0, 600.0))
                .color(t.text_secondary)
                .key("kasir-result-count"),
        )
    } else {
        None
    };

    row()
        .key("kasir-search-row")
        .w_full()
        .items_center()
        .gap(10.0)
        .child(
            el().key("kasir-search-wrap")
                .grow(1.0)
                .min_w(180.0)
                .child(input.build(k).key("kasir-search")),
        )
        .children(count_text)
}

fn category_tab(
    key: String,
    label: &str,
    count: Option<usize>,
    dot_color: Option<rune::Color>,
    active: bool,
    target_slug: &'static str,
    t: &ThemeTokens,
) -> El {
    let mut tab = row()
        .key(key)
        .role("button")
        .label(label)
        .checked(active)
        .focusable(true)
        .press_on_return()
        .min_h(32.0)
        .px(14.0)
        .gap(6.0)
        .items_center()
        .radius(999.0)
        .fill(if active { t.accent_soft } else { t.bg_surface })
        .hover_fill(if active { t.accent_soft } else { t.bg_hover })
        .press_fill(t.bg_active)
        .border(1.0, if active { t.accent_border } else { t.border })
        .on_press(move |s: &mut AppState, tx: &mut Tx| {
            tx.instant();
            s.kasir.selected_category = target_slug.to_string();
            s.kasir.highlighted_index = 0;
        });

    if let Some(dot) = dot_color {
        tab = tab.child(el().size(6.0, 6.0).radius(3.0).fill(dot));
    }

    tab = tab.child(
        text(label)
            .font(body_style(12.0, 600.0))
            .color(if active { t.accent } else { t.text_secondary }),
    );

    if let Some(c) = count {
        tab = tab.child(
            text(c.to_string())
                .font(body_style(11.0, 600.0))
                .color(if active { t.accent } else { t.text_muted }),
        );
    }

    tab
}

fn category_tabs(k_state: &KasirState, t: &ThemeTokens) -> El {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for s in &k_state.services {
        *counts.entry(s.category.as_str()).or_insert(0) += 1;
    }

    let mut tabs = row()
        .key("kasir-category-tabs")
        .role("group")
        .label("Kategori layanan")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .child(category_tab(
            "kasir-cat-semua".to_string(),
            "Semua",
            (!k_state.services.is_empty()).then_some(k_state.services.len()),
            None,
            k_state.selected_category == "semua",
            "semua",
            t,
        ));

    for (cat, label) in SERVICE_CATEGORIES {
        let slug = category_slug(cat);
        let count = counts.get(slug).copied().unwrap_or(0);
        if count == 0 {
            continue;
        }
        let accent = category_accent(cat, t);
        tabs = tabs.child(category_tab(
            format!("kasir-cat-{slug}"),
            label,
            Some(count),
            Some(accent.fg),
            k_state.selected_category == slug,
            slug,
            t,
        ));
    }

    tabs
}

fn quick_add_button(key: String, label: &str, service: Service, qty: f64, t: &ThemeTokens) -> El {
    el().key(key)
        .role("button")
        .label(format!("Tambah {qty:.0} {}", service.name))
        .focusable(true)
        .press_on_return()
        .min_h(30.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(t.bg_subtle)
        .hover_fill(t.accent_soft)
        .press_fill(t.bg_active)
        .border(1.0, t.border)
        .on_press(move |s: &mut AppState, _tx: &mut Tx| {
            s.kasir.add_to_cart(service.clone(), qty);
        })
        .child(
            text(label)
                .font(body_style(12.0, 600.0))
                .color(t.text_primary),
        )
}

fn service_card(
    service: &Service,
    qty_in_cart: i64,
    applied_tier_id: Option<&str>,
    highlighted: bool,
    t: &ThemeTokens,
) -> El {
    let cat = parse_category(&service.category);
    let accent = category_accent(cat, t);
    let unit_text = unit_label(&service.unit).to_lowercase();

    let mut sorted_tiers = service.tiers.clone();
    sorted_tiers.sort_by_key(|tier| tier.min_qty);

    let pill = row()
        .key(format!("kasir-card-pill-{}", service.id))
        .px(7.0)
        .py(2.0)
        .gap(5.0)
        .items_center()
        .radius(999.0)
        .fill(accent.bg)
        .border(1.0, accent.border)
        .child(el().size(6.0, 6.0).radius(3.0).fill(accent.fg))
        .child(
            text(category_label(cat))
                .font(body_style(11.0, 600.0))
                .color(accent.fg)
                .truncate(),
        );

    let mut top_row = row()
        .w_full()
        .justify_between()
        .items_center()
        .gap(6.0)
        .child(pill);

    if qty_in_cart > 0 {
        top_row = top_row.child(
            el().key(format!("kasir-card-badge-{}", service.id))
                .px(7.0)
                .py(2.0)
                .radius(999.0)
                .fill(t.accent_solid)
                .child(
                    text(format!("{}×", format_qty(Some(qty_in_cart as f64), 0)))
                        .font(body_style(11.0, 700.0))
                        .color(t.accent_contrast),
                ),
        );
    }

    let price_row = row()
        .w_full()
        .items_baseline()
        .flex_wrap()
        .gap(4.0)
        .child(
            text(format_rupiah_i64(service.price))
                .font(body_style(15.0, 700.0))
                .color(t.text_primary),
        )
        .child(
            text(format!("/ {unit_text}"))
                .font(body_style(12.0, 400.0))
                .color(t.text_muted),
        );

    let mut main_area = col()
        .key(format!("kasir-service-card-{}", service.id))
        .role("button")
        .label(format!(
            "Tambah 1 {}, harga {} per {}",
            service.name,
            format_rupiah_i64(service.price),
            unit_text
        ))
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .w_full()
        .px(12.0)
        .pt(11.0)
        .pb(9.0)
        .gap(6.0)
        .fill(if qty_in_cart > 0 {
            t.bg_active
        } else {
            t.bg_surface
        })
        .hover_fill(if qty_in_cart > 0 {
            t.bg_active
        } else {
            t.bg_hover
        })
        .press_fill(t.bg_active)
        .on_press({
            let srv = service.clone();
            move |s: &mut AppState, _tx: &mut Tx| {
                s.kasir.add_to_cart(srv.clone(), 1.0);
            }
        })
        .child(top_row)
        .child(
            text(&service.name)
                .font(body_style(13.0, 600.0))
                .color(t.text_primary)
                .wrap(),
        )
        .child(price_row);

    if !sorted_tiers.is_empty() {
        let mut tiers_col = col().w_full().gap(3.0).pt(2.0);
        for tier in sorted_tiers.iter().take(2) {
            let is_active = applied_tier_id == Some(tier.id.as_str());
            tiers_col = tiers_col.child(
                el().px(7.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(if is_active { t.success_soft } else { t.bg_subtle })
                    .border(
                        1.0,
                        if is_active {
                            t.success_border
                        } else {
                            t.border
                        },
                    )
                    .child(
                        text(format_tier_hint(tier, &service.unit))
                            .font(body_style(11.0, if is_active { 600.0 } else { 500.0 }))
                            .color(if is_active {
                                t.success
                            } else {
                                t.text_secondary
                            })
                            .wrap(),
                    ),
            );
        }
        if sorted_tiers.len() > 2 {
            tiers_col = tiers_col.child(
                text(format!("+{} tier", sorted_tiers.len() - 2))
                    .font(body_style(11.0, 400.0))
                    .color(t.text_muted),
            );
        }
        main_area = main_area.child(tiers_col);
    }

    main_area = main_area.child(spacer());

    let footer_actions = row()
        .w_full()
        .px(10.0)
        .py(7.0)
        .justify_between()
        .items_center()
        .gap(6.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .fill(if qty_in_cart > 0 {
            t.bg_active
        } else {
            t.bg_subtle
        })
        .child(
            text("Klik: +1")
                .font(body_style(11.0, 500.0))
                .color(t.text_muted),
        )
        .child(
            row()
                .gap(5.0)
                .items_center()
                .child(quick_add_button(
                    format!("kasir-service-add10-{}", service.id),
                    "+10",
                    service.clone(),
                    10.0,
                    t,
                ))
                .child(quick_add_button(
                    format!("kasir-service-add50-{}", service.id),
                    "+50",
                    service.clone(),
                    50.0,
                    t,
                )),
        );

    let mut card = col()
        .key(format!("kasir-service-wrap-{}", service.id))
        .w_full()
        .h_full()
        .min_w(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(if qty_in_cart > 0 {
            t.bg_active
        } else {
            t.bg_surface
        })
        .border(
            if highlighted { 1.5 } else { 1.0 },
            if highlighted {
                t.accent
            } else if qty_in_cart > 0 {
                t.accent_border
            } else {
                t.border
            },
        )
        .child(main_area)
        .child(footer_actions);

    if highlighted {
        card = card.outline(2.0, 1.0, t.focus_ring);
    }

    card
}

fn transfer_tile(transfer_count: usize, t: &ThemeTokens) -> El {
    let pill = row()
        .key("kasir-transfer-tile-pill")
        .px(7.0)
        .py(2.0)
        .gap(5.0)
        .items_center()
        .radius(999.0)
        .fill(t.bg_surface)
        .border(1.0, t.success_border)
        .child(icon(&icons::TRANSFER, 12.0).color(t.success))
        .child(
            text("BRILink")
                .font(body_style(11.0, 700.0))
                .color(t.success),
        );

    let mut top_row = row()
        .w_full()
        .justify_between()
        .items_center()
        .gap(6.0)
        .child(pill);

    if transfer_count > 0 {
        top_row = top_row.child(
            el().key("kasir-transfer-tile-badge")
                .px(7.0)
                .py(2.0)
                .radius(999.0)
                .fill(t.success)
                .child(
                    text(format!("{transfer_count}×"))
                        .font(body_style(11.0, 700.0))
                        .color(t.success_contrast),
                ),
        );
    }

    let main_area = col()
        .grow(1.0)
        .w_full()
        .px(12.0)
        .pt(11.0)
        .pb(9.0)
        .gap(6.0)
        .child(top_row)
        .child(
            text("Transfer / BRILink")
                .font(body_style(13.0, 700.0))
                .color(t.text_primary)
                .wrap(),
        )
        .child(
            text("Transfer bank, tarik tunai, top up & tagihan")
                .font(body_style(12.0, 500.0))
                .color(t.text_secondary)
                .wrap(),
        )
        .child(spacer());

    let footer = row()
        .w_full()
        .px(10.0)
        .py(7.0)
        .justify_between()
        .items_center()
        .gap(6.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.success_border)
        .fill(t.bg_surface)
        .child(
            text("Klik / Enter")
                .font(body_style(11.0, 500.0))
                .color(t.text_muted),
        )
        .child(
            row()
                .items_center()
                .gap(4.0)
                .min_h(30.0)
                .px(10.0)
                .radius(6.0)
                .fill(t.success_soft)
                .border(1.0, t.success_border)
                .child(icon(&icons::PLUS, 11.0).color(t.success))
                .child(
                    text("Tambah")
                        .font(body_style(12.0, 600.0))
                        .color(t.success),
                ),
        );

    col()
        .key("kasir-transfer-tile")
        .role("button")
        .label("Tambah layanan Transfer atau BRILink")
        .focusable(true)
        .press_on_return()
        .w_full()
        .h_full()
        .min_w(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(t.success_soft)
        .hover_fill(t.bg_active)
        .press_fill(t.bg_active)
        .border(1.5, t.success_border)
        .on_press(|s: &mut AppState, _tx: &mut Tx| {
            s.kasir.open_add_transfer_modal();
        })
        .child(main_area)
        .child(footer)
}

fn loading_skeleton(t: &ThemeTokens) -> El {
    el().key("kasir-catalog-loading")
        .role("status")
        .w_full()
        .auto_fill_columns(160.0)
        .gap(10.0)
        .children((0..6).map(|idx| {
            col()
                .key(format!("kasir-skel-{idx}"))
                .w_full()
                .min_h(136.0)
                .padding(12.0)
                .gap(10.0)
                .radius(10.0)
                .fill(t.bg_surface)
                .border(1.0, t.border)
                .child(el().w(68.0).h(18.0).radius(6.0).fill(t.bg_subtle))
                .child(el().w_frac(0.85).h(16.0).radius(4.0).fill(t.bg_subtle))
                .child(spacer())
                .child(el().w_frac(0.5).h(16.0).radius(4.0).fill(t.bg_subtle))
                .child(el().w_full().h(24.0).radius(6.0).fill(t.bg_subtle))
        }))
}

pub(super) fn view(s: &AppState, t: &ThemeTokens, k: &Kit, compact_vertical: bool) -> El {
    let ks = &s.kasir;
    let filtered = ks.filtered_services();
    let filtered_count = filtered.len();
    let show_transfer_tile = transfer_tile_matches_query(&ks.search_edit.text);

    let mut cart_qty: HashMap<&str, i64> = HashMap::new();
    for entry in &ks.cart.cart {
        cart_qty.insert(entry.service.id.as_str(), entry.qty);
    }

    let body = if ks.loading {
        loading_skeleton(t)
    } else if let Some(err) = &ks.load_error {
        app_ctx::error_banner("kasir-load-error", "Gagal memuat daftar layanan", err)
            .variant(ErrorBannerVariant::Empty)
            .on_retry(|s: &mut AppState| load_services(s))
            .build(t, k)
    } else if ks.services.is_empty() && !show_transfer_tile {
        let reload_btn = Button::new("Muat ulang")
            .skin(secondary_button_skin(t, k))
            .control_size(ControlSize::Regular)
            .icon(&icons::REFRESH)
            .on_press(|s: &mut AppState| load_services(s))
            .build(k)
            .key("kasir-empty-reload-btn");
        EmptyState::new("Belum ada layanan aktif")
            .key("kasir-services-empty")
            .description(
                "Daftar layanan belum tersedia. Muat ulang untuk mengambil data layanan.",
            )
            .action(reload_btn)
            .build(t)
    } else if filtered.is_empty() && !show_transfer_tile {
        let reset_btn = Button::new("Reset pencarian")
            .skin(secondary_button_skin(t, k))
            .control_size(ControlSize::Regular)
            .on_press(|s: &mut AppState, tx: &mut Tx| {
                s.kasir.search_edit = TextEdit::new("");
                s.kasir.selected_category = "semua".to_string();
                s.kasir.highlighted_index = 0;
                tx.focus("kasir-search", true);
            })
            .build(k)
            .key("kasir-reset-filter-btn");
        EmptyState::new("Layanan tidak ditemukan")
            .key("kasir-filtered-empty")
            .description("Tidak ada layanan yang cocok dengan kata kunci atau kategori yang dipilih.")
            .icon(&icons::SEARCH)
            .action(reset_btn)
            .build(t)
    } else {
        let mut cards = Vec::with_capacity(filtered.len() + usize::from(show_transfer_tile));
        if show_transfer_tile {
            cards.push(transfer_tile(ks.cart.transfers.len(), t));
        }
        cards.extend(filtered.into_iter().enumerate().map(|(idx, service)| {
            let qty = cart_qty.get(service.id.as_str()).copied().unwrap_or(0);
            let tier_id = active_tier_id(service, qty);
            let highlighted = idx == ks.highlighted_index;
            service_card(service, qty, tier_id.as_deref(), highlighted, t)
        }));
        el().key("kasir-catalog-grid")
            .role("region")
            .label("Daftar kartu layanan")
            .w_full()
            .auto_fill_columns(160.0)
            .gap(10.0)
            .children(cards)
    };

    let _ = KasirCart::unit_price;

    let mut scroll_area = col()
        .key("kasir-catalog-scroll")
        .w_full()
        .padding(4.0)
        .child(body);

    if !compact_vertical {
        scroll_area = scroll_area
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default());
    }

    let mut root = col()
        .key("kasir-catalog-panel")
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(search_row(ks, filtered_count, t, k))
                .child(category_tabs(ks, t)),
        )
        .child(scroll_area);

    if !compact_vertical {
        root = root.grow(1.0).h_full().min_h(0.0);
    }

    root
}
