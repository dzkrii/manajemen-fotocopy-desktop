//! Halaman aplikasi dan komponen `ThemeSelectorCard` yang diporting dari SvelteKit.

use rune::tok::motion;
use rune::{Color, ColorScheme, El, Icon, TextStyle, Tx, col, el, icon, row, spacer, text};
use rune_kit::{Badge, BadgeVariant, Callout, CalloutVariant, Card, Kit};

use crate::format::{
    PaymentMethod, ServiceCategory, category_label, format_date_long, format_qty, format_rupiah,
    format_rupiah_i64, payment_method_label,
};
use crate::icons;
use crate::theme::{
    DEFAULT_DARK_THEME, DEFAULT_LIGHT_THEME, ThemeDefinition, ThemeId, ThemeKind, ThemePreference,
    ThemePreviewPalette, ThemeTokens, get_theme_definition, get_themes_by_kind,
};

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

pub struct AppState {
    pub active_page: NavPage,
    pub theme_pref: ThemePreference,
    pub system_dark_override: Option<bool>,
    pub store_name: String,
    pub store_address: String,
    pub store_phone: String,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            active_page: NavPage::Kasir,
            theme_pref: ThemePreference::Sistem,
            system_dark_override: None,
            store_name: "Toko Fotocopy".to_string(),
            store_address: "Jl. Contoh No. 12, Jakarta".to_string(),
            store_phone: "0812-3456-7890".to_string(),
        }
    }
}

impl AppState {
    pub fn effective_system_dark(&self, cx_dark: bool) -> bool {
        self.system_dark_override.unwrap_or(cx_dark)
    }

    pub fn resolved_theme_id(&self, cx_dark: bool) -> ThemeId {
        self.theme_pref.resolve(self.effective_system_dark(cx_dark))
    }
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

fn body_style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

fn page_header(title: &str, subtitle: &str, t: &ThemeTokens) -> El {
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

fn section_card(t: &ThemeTokens, k: &Kit) -> El {
    let _ = k;
    col()
        .w_full()
        .padding(20.0)
        .gap(16.0)
        .radius(10.0)
        .fill(t.bg_surface)
        .border(1.0, t.border)
}

fn placeholder_callout(t: &ThemeTokens, k: &Kit, detail: &str) -> El {
    let _ = t;
    Callout::new()
        .variant(CalloutVariant::Info)
        .title("Kerangka UI Fase 1")
        .description(detail)
        .build(k)
}

fn radio_mark(selected: bool, t: &ThemeTokens) -> El {
    let ring = el()
        .size(16.0, 16.0)
        .radius(8.0)
        .center()
        .fill(if selected {
            t.accent_soft
        } else {
            t.bg_surface
        })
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

fn system_swatch(terang: ThemePreviewPalette, gelap: ThemePreviewPalette, t: &ThemeTokens) -> El {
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
        .fill(if system_selected {
            t.bg_active
        } else {
            t.bg_subtle
        })
        .hover_fill(if system_selected {
            t.bg_active
        } else {
            t.bg_hover
        })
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

fn info_row(label: &str, value: &str, t: &ThemeTokens) -> El {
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

fn view_pengaturan(s: &AppState, cx_dark: bool, t: &ThemeTokens, k: &Kit) -> El {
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

fn summary_tile(title: &str, value: &str, hint: &str, t: &ThemeTokens) -> El {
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

fn category_pill(cat: ServiceCategory, t: &ThemeTokens) -> El {
    let accent = match cat {
        ServiceCategory::Fotocopy => t.categories.fotocopy,
        ServiceCategory::Print => t.categories.print,
        ServiceCategory::Scan => t.categories.scan,
        ServiceCategory::Jilid => t.categories.jilid,
        ServiceCategory::Laminating => t.categories.laminating,
        ServiceCategory::Atk | ServiceCategory::Lainnya => t.categories.atk,
    };
    el().px(10.0)
        .py(5.0)
        .radius(999.0)
        .fill(accent.bg)
        .border(1.0, accent.border)
        .child(
            text(category_label(cat))
                .font(body_style(12.5, 600.0))
                .color(accent.fg),
        )
}

fn view_kasir(t: &ThemeTokens, k: &Kit) -> El {
    let sample_services = [
        ("Fotocopy Hitam Putih A4", ServiceCategory::Fotocopy, 300),
        ("Print Warna A4", ServiceCategory::Print, 1500),
        ("Scan Dokumen PDF", ServiceCategory::Scan, 2000),
        ("Jilid Lakban + Mika", ServiceCategory::Jilid, 5000),
        ("Laminating KTP / A4", ServiceCategory::Laminating, 4000),
    ];

    col()
        .key("page-kasir")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Kasir",
            "Catat transaksi fotocopy, print, jilid, dan penjualan ATK dengan cepat.",
            t,
        ))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .children(
                    [
                        ServiceCategory::Fotocopy,
                        ServiceCategory::Print,
                        ServiceCategory::Scan,
                        ServiceCategory::Jilid,
                        ServiceCategory::Laminating,
                        ServiceCategory::Atk,
                    ]
                    .into_iter()
                    .map(|c| category_pill(c, t)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(
                    section_card(t, k)
                        .grow(2.0)
                        .min_w(0.0)
                        .child(
                            text("Katalog Layanan (Contoh Tata Letak)")
                                .font(body_style(16.0, 700.0))
                                .color(t.text_primary),
                        )
                        .children(sample_services.into_iter().map(|(name, cat, price)| {
                            row()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .padding(10.0)
                                .radius(8.0)
                                .fill(t.bg_subtle)
                                .border(1.0, t.border)
                                .child(
                                    row()
                                        .gap(10.0)
                                        .items_center()
                                        .child(category_pill(cat, t))
                                        .child(
                                            text(name)
                                                .font(body_style(13.5, 600.0))
                                                .color(t.text_primary),
                                        ),
                                )
                                .child(
                                    text(format_rupiah_i64(price))
                                        .font(body_style(13.5, 700.0))
                                        .color(t.accent),
                                )
                        })),
                )
                .child(
                    section_card(t, k)
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text("Keranjang Transaksi")
                                .font(body_style(16.0, 700.0))
                                .color(t.text_primary),
                        )
                        .child(info_row("Jumlah item", "0 item", t))
                        .child(info_row(
                            "Metode bayar",
                            payment_method_label(PaymentMethod::Tunai),
                            t,
                        ))
                        .child(info_row("Total tagihan", &format_rupiah(Some(0.0)), t))
                        .child(placeholder_callout(
                            t,
                            k,
                            "Integrasi keranjang, harga bertingkat, dan cetak struk akan dihubungkan ke fotocopy-core.",
                        )),
                ),
        )
}

fn view_riwayat(t: &ThemeTokens, k: &Kit) -> El {
    col()
        .key("page-riwayat")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Riwayat",
            "Telusuri daftar transaksi selesai dan dibatalkan beserta detail pembayarannya.",
            t,
        ))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(summary_tile(
                    "Tanggal contoh",
                    &format_date_long("2026-12-17"),
                    "Filter rentang tanggal",
                    t,
                ))
                .child(summary_tile(
                    "Total transaksi",
                    "0 transaksi",
                    "Menunggu data lokal",
                    t,
                ))
                .child(summary_tile(
                    "Omzet periode",
                    &format_rupiah(Some(0.0)),
                    "Hanya transaksi selesai",
                    t,
                )),
        )
        .child(
            section_card(t, k)
                .child(
                    text("Daftar Transaksi")
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(placeholder_callout(
                    t,
                    k,
                    "Tabel transaksi dengan pagination, pencarian nota, dan dialog pembatalan akan dihubungkan ke fotocopy-core.",
                )),
        )
}

fn view_layanan(t: &ThemeTokens, k: &Kit) -> El {
    col()
        .key("page-layanan")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Layanan",
            "Atur katalog layanan, kategori, harga satuan, serta harga grosir bertingkat.",
            t,
        ))
        .child(
            Card::new()
                .title("Daftar Layanan & Tarif", None)
                .child(
                    col()
                        .w_full()
                        .gap(12.0)
                        .child(info_row(
                            "Contoh tarif bertingkat (≥ 50 lembar)",
                            &format!("{} / lembar", format_rupiah_i64(250)),
                            t,
                        ))
                        .child(placeholder_callout(
                            t,
                            k,
                            "CRUD layanan, tier harga grosir, dan pemakaian stok per unit akan dihubungkan ke fotocopy-core.",
                        )),
                )
                .build(k),
        )
}

fn view_stok(t: &ThemeTokens, k: &Kit) -> El {
    col()
        .key("page-stok")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Stok",
            "Pantau persediaan kertas, tinta/toner, plastik laminating, dan bahan habis pakai.",
            t,
        ))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(summary_tile(
                    "Contoh satuan desimal",
                    &format!("{} liter", format_qty(Some(2.5), 3)),
                    "Mendukung pecahan toner/tinta",
                    t,
                ))
                .child(summary_tile(
                    "Stok menipis",
                    "0 item",
                    "Ambang minimum per bahan",
                    t,
                )),
        )
        .child(
            section_card(t, k)
                .child(
                    text("Riwayat Pergerakan Stok")
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(placeholder_callout(
                    t,
                    k,
                    "Tabel stok barang dan mutasi masuk/keluar/koreksi akan dihubungkan ke fotocopy-core.",
                )),
        )
}

fn view_laporan(t: &ThemeTokens, k: &Kit) -> El {
    col()
        .key("page-laporan")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Laporan",
            "Ringkasan pendapatan harian, rentang tanggal, komposisi pembayaran, dan layanan terlaris.",
            t,
        ))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(summary_tile(
                    "Pendapatan hari ini",
                    &format_rupiah(Some(0.0)),
                    &format_date_long("2026-12-17"),
                    t,
                ))
                .child(summary_tile(
                    "Rata-rata nota",
                    &format_rupiah(Some(0.0)),
                    "Tunai, Transfer, QRIS",
                    t,
                ))
                .child(summary_tile(
                    "Transaksi batal",
                    "0 nota",
                    "Tingkat pembatalan 0%",
                    t,
                )),
        )
        .child(
            section_card(t, k)
                .child(
                    text("Visualisasi Laporan")
                        .font(body_style(16.0, 700.0))
                        .color(t.text_primary),
                )
                .child(placeholder_callout(
                    t,
                    k,
                    "Grafik tren (LineChart), daftar batang (BarChart), serta DonutChart/Heatmap kustom akan diisi dari data fotocopy-core.",
                )),
        )
}

pub fn render_active_page(s: &AppState, cx_dark: bool, t: &ThemeTokens, k: &Kit) -> El {
    match s.active_page {
        NavPage::Kasir => view_kasir(t, k),
        NavPage::Riwayat => view_riwayat(t, k),
        NavPage::Layanan => view_layanan(t, k),
        NavPage::Stok => view_stok(t, k),
        NavPage::Laporan => view_laporan(t, k),
        NavPage::Pengaturan => view_pengaturan(s, cx_dark, t, k),
    }
}

pub fn accent_swatch_dot(color: Color) -> El {
    el().size(10.0, 10.0).radius(2.0).fill(color)
}
