//! Sistem tema dan token warna yang diporting dari `tokens.css` dan `themes.ts`.

use rune::Color;
use rune_kit::{ButtonMetrics, FieldMetrics, Kit, PaletteFocus, PaletteSeed, SegmentedMetrics};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeKind {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ThemeId {
    #[default]
    Terang,
    Krem,
    Gelap,
    Malam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ThemePreference {
    #[default]
    Sistem,
    Theme(ThemeId),
}

pub const DEFAULT_LIGHT_THEME: ThemeId = ThemeId::Terang;
pub const DEFAULT_DARK_THEME: ThemeId = ThemeId::Gelap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemePreviewPalette {
    pub bg_app: Color,
    pub bg_surface: Color,
    pub bg_subtle: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub success: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CategoryAccent {
    pub bg: Color,
    pub fg: Color,
    pub border: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CategoryPalette {
    pub fotocopy: CategoryAccent,
    pub print: CategoryAccent,
    pub scan: CategoryAccent,
    pub jilid: CategoryAccent,
    pub laminating: CategoryAccent,
    pub atk: CategoryAccent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModuleTilePalette {
    /// Warna awal gradasi diagonal kotak ikon (kiri-atas).
    pub tile_top: Color,
    /// Warna akhir gradasi diagonal kotak ikon (kanan-bawah).
    pub tile_bottom: Color,
    /// Warna aksen modul untuk border hover kartu dan ikon top bar.
    pub accent: Color,
    /// Warna border lembut modul pada kartu hover atau tombol aktif top bar.
    pub accent_border: Color,
    /// Warna latar tipis aksen modul pada tombol aktif top bar.
    pub accent_soft: Color,
    /// Warna bayangan lembut di bawah kotak ikon modul.
    pub shadow: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModulePalette {
    pub kasir: ModuleTilePalette,
    pub riwayat: ModuleTilePalette,
    pub layanan: ModuleTilePalette,
    pub stok: ModuleTilePalette,
    pub laporan: ModuleTilePalette,
    pub pengaturan: ModuleTilePalette,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartPalette {
    pub series: [Color; 8],
    pub heat: [Color; 5],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeTokens {
    pub kind: ThemeKind,
    pub bg_app: Color,
    pub bg_surface: Color,
    pub bg_subtle: Color,
    pub bg_hover: Color,
    pub bg_active: Color,

    pub border: Color,
    pub border_strong: Color,

    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,

    pub accent: Color,
    pub accent_hover: Color,
    pub accent_solid: Color,
    pub accent_solid_hover: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    pub accent_contrast: Color,
    pub accent_kbd_bg: Color,

    pub success: Color,
    pub success_soft: Color,
    pub success_border: Color,
    pub success_contrast: Color,

    pub warning: Color,
    pub warning_soft: Color,
    pub warning_border: Color,

    pub danger: Color,
    pub danger_hover: Color,
    pub danger_soft: Color,
    pub danger_border: Color,
    pub danger_solid: Color,
    pub danger_solid_hover: Color,
    pub danger_contrast: Color,

    pub backdrop: Color,
    pub switch_thumb: Color,
    pub tactile_raised: Color,
    pub tactile_well: Color,
    pub tactile_edge: Color,
    pub focus_ring: Color,

    pub categories: CategoryPalette,
    pub modules: ModulePalette,
    pub charts: ChartPalette,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeDefinition {
    pub id: ThemeId,
    pub slug: &'static str,
    pub name: &'static str,
    pub kind: ThemeKind,
    pub description: &'static str,
    pub preview: ThemePreviewPalette,
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::srgb_u8(r, g, b).alpha(a)
}

impl ThemeId {
    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug {
            "terang" => Some(Self::Terang),
            "krem" => Some(Self::Krem),
            "gelap" => Some(Self::Gelap),
            "malam" => Some(Self::Malam),
            _ => None,
        }
    }
}

impl ThemePreference {
    pub fn resolve(self, system_prefers_dark: bool) -> ThemeId {
        match self {
            Self::Sistem => {
                if system_prefers_dark {
                    DEFAULT_DARK_THEME
                } else {
                    DEFAULT_LIGHT_THEME
                }
            }
            Self::Theme(id) => id,
        }
    }
}

pub fn all_themes() -> [ThemeDefinition; 4] {
    [
        ThemeDefinition {
            id: ThemeId::Terang,
            slug: "terang",
            name: "Terang",
            kind: ThemeKind::Light,
            description: "Tampilan bersih dengan aksen biru klasik.",
            preview: ThemePreviewPalette {
                bg_app: Color::srgb(0xf4f5f7),
                bg_surface: Color::srgb(0xffffff),
                bg_subtle: Color::srgb(0xf8f9fb),
                border: Color::srgb(0xcbd2dd),
                text_primary: Color::srgb(0x111827),
                text_muted: Color::srgb(0x5c6472),
                accent: Color::srgb(0x1d4ed8),
                success: Color::srgb(0x047857),
            },
        },
        ThemeDefinition {
            id: ThemeId::Krem,
            slug: "krem",
            name: "Krem Hangat",
            kind: ThemeKind::Light,
            description: "Nuansa kertas hangat yang lembut di mata.",
            preview: ThemePreviewPalette {
                bg_app: Color::srgb(0xf3ede2),
                bg_surface: Color::srgb(0xfffcf5),
                bg_subtle: Color::srgb(0xf8f3ea),
                border: Color::srgb(0xc9bca6),
                text_primary: Color::srgb(0x1f1a14),
                text_muted: Color::srgb(0x635748),
                accent: Color::srgb(0x0f766e),
                success: Color::srgb(0x166534),
            },
        },
        ThemeDefinition {
            id: ThemeId::Gelap,
            slug: "gelap",
            name: "Gelap",
            kind: ThemeKind::Dark,
            description: "Mode gelap netral dengan kontras seimbang.",
            preview: ThemePreviewPalette {
                bg_app: Color::srgb(0x0f1218),
                bg_surface: Color::srgb(0x171b24),
                bg_subtle: Color::srgb(0x1d222d),
                border: Color::srgb(0x3c465b),
                text_primary: Color::srgb(0xf3f4f6),
                text_muted: Color::srgb(0x94a3b8),
                accent: Color::srgb(0x60a5fa),
                success: Color::srgb(0x34d399),
            },
        },
        ThemeDefinition {
            id: ThemeId::Malam,
            slug: "malam",
            name: "Biru Malam",
            kind: ThemeKind::Dark,
            description: "Biru malam teduh untuk kenyamanan kerja malam.",
            preview: ThemePreviewPalette {
                bg_app: Color::srgb(0x09111e),
                bg_surface: Color::srgb(0x0f1a2e),
                bg_subtle: Color::srgb(0x16233b),
                border: Color::srgb(0x344e78),
                text_primary: Color::srgb(0xeef4ff),
                text_muted: Color::srgb(0x8fa7cc),
                accent: Color::srgb(0x38bdf8),
                success: Color::srgb(0x34d399),
            },
        },
    ]
}

pub fn get_theme_definition(id: ThemeId) -> ThemeDefinition {
    all_themes()
        .into_iter()
        .find(|t| t.id == id)
        .unwrap_or_else(|| all_themes()[0])
}

pub fn get_themes_by_kind(kind: ThemeKind) -> Vec<ThemeDefinition> {
    all_themes()
        .into_iter()
        .filter(|t| t.kind == kind)
        .collect()
}

fn light_charts(border: Color) -> ChartPalette {
    let _ = border;
    ChartPalette {
        series: [
            Color::srgb(0x257de0),
            Color::srgb(0xf47230),
            Color::srgb(0x00b894),
            Color::srgb(0xf2a600),
            Color::srgb(0xee7fac),
            Color::srgb(0x008a17),
            Color::srgb(0x6a4ce2),
            Color::srgb(0xec4647),
        ],
        heat: [
            Color::srgb(0xeef4fb),
            Color::srgb(0xcce3fd),
            Color::srgb(0x84b9f3),
            Color::srgb(0x338ced),
            Color::srgb(0x1757ac),
        ],
    }
}

fn dark_charts() -> ChartPalette {
    ChartPalette {
        series: [
            Color::srgb(0x338ced),
            Color::srgb(0xe76624),
            Color::srgb(0x00a888),
            Color::srgb(0xd28e05),
            Color::srgb(0xe24d8b),
            Color::srgb(0x0aac23),
            Color::srgb(0x9887ef),
            Color::srgb(0xeb6263),
        ],
        heat: [
            Color::srgb(0x273247),
            Color::srgb(0x1757ac),
            Color::srgb(0x338ced),
            Color::srgb(0x6aabf1),
            Color::srgb(0xb6d5f8),
        ],
    }
}

fn light_modules() -> ModulePalette {
    ModulePalette {
        kasir: ModuleTilePalette {
            tile_top: Color::srgb(0x149186),
            tile_bottom: Color::srgb(0x0b6b63),
            accent: Color::srgb(0x0c7167),
            accent_border: rgba(12, 113, 103, 0.42),
            accent_soft: rgba(12, 113, 103, 0.11),
            shadow: rgba(11, 107, 99, 0.28),
        },
        riwayat: ModuleTilePalette {
            tile_top: Color::srgb(0x7456d4),
            tile_bottom: Color::srgb(0x5438b0),
            accent: Color::srgb(0x5b3ec0),
            accent_border: rgba(91, 62, 192, 0.42),
            accent_soft: rgba(91, 62, 192, 0.11),
            shadow: rgba(84, 56, 176, 0.28),
        },
        layanan: ModuleTilePalette {
            tile_top: Color::srgb(0xd2621e),
            tile_bottom: Color::srgb(0xad4611),
            accent: Color::srgb(0xb34712),
            accent_border: rgba(179, 71, 18, 0.42),
            accent_soft: rgba(179, 71, 18, 0.11),
            shadow: rgba(173, 70, 17, 0.28),
        },
        stok: ModuleTilePalette {
            tile_top: Color::srgb(0xb86f09),
            tile_bottom: Color::srgb(0x8d4e05),
            accent: Color::srgb(0x945406),
            accent_border: rgba(148, 84, 6, 0.42),
            accent_soft: rgba(148, 84, 6, 0.11),
            shadow: rgba(141, 78, 5, 0.28),
        },
        laporan: ModuleTilePalette {
            tile_top: Color::srgb(0x2b74d8),
            tile_bottom: Color::srgb(0x1a53ad),
            accent: Color::srgb(0x1d4ed8),
            accent_border: rgba(29, 78, 216, 0.42),
            accent_soft: rgba(29, 78, 216, 0.11),
            shadow: rgba(26, 83, 173, 0.28),
        },
        pengaturan: ModuleTilePalette {
            tile_top: Color::srgb(0x5b6b80),
            tile_bottom: Color::srgb(0x3f4c5e),
            accent: Color::srgb(0x475569),
            accent_border: rgba(71, 85, 105, 0.42),
            accent_soft: rgba(71, 85, 105, 0.11),
            shadow: rgba(63, 76, 94, 0.24),
        },
    }
}

fn dark_modules() -> ModulePalette {
    ModulePalette {
        kasir: ModuleTilePalette {
            tile_top: Color::srgb(0x149186),
            tile_bottom: Color::srgb(0x0b6b63),
            accent: Color::srgb(0x2dd4bf),
            accent_border: rgba(45, 212, 191, 0.46),
            accent_soft: rgba(45, 212, 191, 0.08),
            shadow: rgba(4, 24, 22, 0.50),
        },
        riwayat: ModuleTilePalette {
            tile_top: Color::srgb(0x7456d4),
            tile_bottom: Color::srgb(0x5438b0),
            accent: Color::srgb(0xb49cfc),
            accent_border: rgba(180, 156, 252, 0.46),
            accent_soft: rgba(180, 156, 252, 0.08),
            shadow: rgba(12, 8, 30, 0.50),
        },
        layanan: ModuleTilePalette {
            tile_top: Color::srgb(0xd2621e),
            tile_bottom: Color::srgb(0xad4611),
            accent: Color::srgb(0xfb923c),
            accent_border: rgba(251, 146, 60, 0.46),
            accent_soft: rgba(251, 146, 60, 0.08),
            shadow: rgba(28, 12, 4, 0.50),
        },
        stok: ModuleTilePalette {
            tile_top: Color::srgb(0xb86f09),
            tile_bottom: Color::srgb(0x8d4e05),
            accent: Color::srgb(0xfbbf24),
            accent_border: rgba(251, 191, 36, 0.46),
            accent_soft: rgba(251, 191, 36, 0.08),
            shadow: rgba(24, 14, 3, 0.50),
        },
        laporan: ModuleTilePalette {
            tile_top: Color::srgb(0x2b74d8),
            tile_bottom: Color::srgb(0x1a53ad),
            accent: Color::srgb(0x60a5fa),
            accent_border: rgba(96, 165, 250, 0.46),
            accent_soft: rgba(96, 165, 250, 0.08),
            shadow: rgba(6, 16, 36, 0.50),
        },
        pengaturan: ModuleTilePalette {
            tile_top: Color::srgb(0x5b6b80),
            tile_bottom: Color::srgb(0x3f4c5e),
            accent: Color::srgb(0xcbd5e1),
            accent_border: rgba(148, 163, 184, 0.46),
            accent_soft: rgba(148, 163, 184, 0.08),
            shadow: rgba(8, 12, 20, 0.50),
        },
    }
}

pub fn theme_tokens(id: ThemeId) -> ThemeTokens {
    match id {
        ThemeId::Terang => ThemeTokens {
            kind: ThemeKind::Light,
            bg_app: Color::srgb(0xf4f5f7),
            bg_surface: Color::srgb(0xffffff),
            bg_subtle: Color::srgb(0xf8f9fb),
            bg_hover: Color::srgb(0xeef1f5),
            bg_active: Color::srgb(0xe6ecf5),
            border: Color::srgb(0xe2e6ed),
            border_strong: Color::srgb(0xcbd2dd),
            text_primary: Color::srgb(0x111827),
            text_secondary: Color::srgb(0x4b5563),
            text_muted: Color::srgb(0x5c6472),
            accent: Color::srgb(0x1d4ed8),
            accent_hover: Color::srgb(0x1e40af),
            accent_solid: Color::srgb(0x1d4ed8),
            accent_solid_hover: Color::srgb(0x1e40af),
            accent_soft: Color::srgb(0xeff6ff),
            accent_border: Color::srgb(0xbfdbfe),
            accent_contrast: Color::WHITE,
            accent_kbd_bg: rgba(255, 255, 255, 0.2),
            success: Color::srgb(0x047857),
            success_soft: Color::srgb(0xecfdf5),
            success_border: Color::srgb(0xa7f3d0),
            success_contrast: Color::WHITE,
            warning: Color::srgb(0xb45309),
            warning_soft: Color::srgb(0xfffbeb),
            warning_border: Color::srgb(0xfde68a),
            danger: Color::srgb(0xb91c1c),
            danger_hover: Color::srgb(0x991b1b),
            danger_soft: Color::srgb(0xfef2f2),
            danger_border: Color::srgb(0xfecaca),
            danger_solid: Color::srgb(0xb91c1c),
            danger_solid_hover: Color::srgb(0x991b1b),
            danger_contrast: Color::WHITE,
            backdrop: rgba(15, 23, 42, 0.48),
            switch_thumb: Color::WHITE,
            tactile_raised: Color::srgb(0xffffff),
            tactile_well: Color::srgb(0xf8f9fb),
            tactile_edge: Color::srgb(0xe2e6ed),
            focus_ring: Color::srgb(0x1d4ed8),
            categories: CategoryPalette {
                fotocopy: CategoryAccent {
                    bg: Color::srgb(0xeff6ff),
                    fg: Color::srgb(0x1d4ed8),
                    border: Color::srgb(0xbfdbfe),
                },
                print: CategoryAccent {
                    bg: Color::srgb(0xeef2ff),
                    fg: Color::srgb(0x4338ca),
                    border: Color::srgb(0xc7d2fe),
                },
                scan: CategoryAccent {
                    bg: Color::srgb(0xecfeff),
                    fg: Color::srgb(0x0e7490),
                    border: Color::srgb(0xa5f3fc),
                },
                jilid: CategoryAccent {
                    bg: Color::srgb(0xfffbeb),
                    fg: Color::srgb(0xb45309),
                    border: Color::srgb(0xfde68a),
                },
                laminating: CategoryAccent {
                    bg: Color::srgb(0xecfdf5),
                    fg: Color::srgb(0x047857),
                    border: Color::srgb(0xa7f3d0),
                },
                atk: CategoryAccent {
                    bg: Color::srgb(0xfff1f2),
                    fg: Color::srgb(0xbe123c),
                    border: Color::srgb(0xfecdd3),
                },
            },
            modules: light_modules(),
            charts: light_charts(Color::srgb(0xe2e6ed)),
        },
        ThemeId::Krem => ThemeTokens {
            kind: ThemeKind::Light,
            bg_app: Color::srgb(0xf3ede2),
            bg_surface: Color::srgb(0xfffcf5),
            bg_subtle: Color::srgb(0xf8f3ea),
            bg_hover: Color::srgb(0xede5d8),
            bg_active: Color::srgb(0xe3d9c8),
            border: Color::srgb(0xe2d8c7),
            border_strong: Color::srgb(0xc9bca6),
            text_primary: Color::srgb(0x1f1a14),
            text_secondary: Color::srgb(0x4d4438),
            text_muted: Color::srgb(0x635748),
            accent: Color::srgb(0x0f766e),
            accent_hover: Color::srgb(0x115e59),
            accent_solid: Color::srgb(0x0f766e),
            accent_solid_hover: Color::srgb(0x115e59),
            accent_soft: Color::srgb(0xe9f6f3),
            accent_border: Color::srgb(0x99dcd2),
            accent_contrast: Color::WHITE,
            accent_kbd_bg: rgba(255, 255, 255, 0.22),
            success: Color::srgb(0x166534),
            success_soft: Color::srgb(0xe7f6ec),
            success_border: Color::srgb(0xa7dfb9),
            success_contrast: Color::WHITE,
            warning: Color::srgb(0x9a4c05),
            warning_soft: Color::srgb(0xfcf3db),
            warning_border: Color::srgb(0xedd393),
            danger: Color::srgb(0xb91c1c),
            danger_hover: Color::srgb(0x991b1b),
            danger_soft: Color::srgb(0xfceceb),
            danger_border: Color::srgb(0xf5bebe),
            danger_solid: Color::srgb(0xb91c1c),
            danger_solid_hover: Color::srgb(0x991b1b),
            danger_contrast: Color::WHITE,
            backdrop: rgba(31, 26, 20, 0.48),
            switch_thumb: Color::srgb(0xfffcf5),
            tactile_raised: Color::srgb(0xfffcf5),
            tactile_well: Color::srgb(0xf8f3ea),
            tactile_edge: Color::srgb(0xe2d8c7),
            focus_ring: Color::srgb(0x0f766e),
            categories: CategoryPalette {
                fotocopy: CategoryAccent {
                    bg: Color::srgb(0xe8f1fc),
                    fg: Color::srgb(0x1e40af),
                    border: Color::srgb(0xbfd6f8),
                },
                print: CategoryAccent {
                    bg: Color::srgb(0xeceefe),
                    fg: Color::srgb(0x3730a3),
                    border: Color::srgb(0xc7ccf9),
                },
                scan: CategoryAccent {
                    bg: Color::srgb(0xe5f6f8),
                    fg: Color::srgb(0x0e7490),
                    border: Color::srgb(0xa6e5ed),
                },
                jilid: CategoryAccent {
                    bg: Color::srgb(0xfbf1da),
                    fg: Color::srgb(0x92400e),
                    border: Color::srgb(0xf3d99d),
                },
                laminating: CategoryAccent {
                    bg: Color::srgb(0xe7f6ec),
                    fg: Color::srgb(0x166534),
                    border: Color::srgb(0xb0e3c2),
                },
                atk: CategoryAccent {
                    bg: Color::srgb(0xfce9eb),
                    fg: Color::srgb(0xbe123c),
                    border: Color::srgb(0xf7c2c9),
                },
            },
            modules: light_modules(),
            charts: light_charts(Color::srgb(0xe2d8c7)),
        },
        ThemeId::Gelap => ThemeTokens {
            kind: ThemeKind::Dark,
            bg_app: Color::srgb(0x0f1218),
            bg_surface: Color::srgb(0x171b24),
            bg_subtle: Color::srgb(0x1d222d),
            bg_hover: Color::srgb(0x252b38),
            bg_active: Color::srgb(0x273247),
            border: Color::srgb(0x2a3140),
            border_strong: Color::srgb(0x3c465b),
            text_primary: Color::srgb(0xf3f4f6),
            text_secondary: Color::srgb(0xcbd5e1),
            text_muted: Color::srgb(0x94a3b8),
            accent: Color::srgb(0x60a5fa),
            accent_hover: Color::srgb(0x93c5fd),
            accent_solid: Color::srgb(0x2563eb),
            accent_solid_hover: Color::srgb(0x1d4ed8),
            accent_soft: rgba(59, 130, 246, 0.16),
            accent_border: rgba(96, 165, 250, 0.36),
            accent_contrast: Color::WHITE,
            accent_kbd_bg: rgba(255, 255, 255, 0.18),
            success: Color::srgb(0x34d399),
            success_soft: rgba(16, 185, 129, 0.14),
            success_border: rgba(52, 211, 153, 0.30),
            success_contrast: Color::srgb(0x042f22),
            warning: Color::srgb(0xfbbf24),
            warning_soft: rgba(245, 158, 11, 0.14),
            warning_border: rgba(251, 191, 36, 0.30),
            danger: Color::srgb(0xf87171),
            danger_hover: Color::srgb(0xfca5a5),
            danger_soft: rgba(239, 68, 68, 0.15),
            danger_border: rgba(248, 113, 113, 0.32),
            danger_solid: Color::srgb(0xc81e1e),
            danger_solid_hover: Color::srgb(0xb91c1c),
            danger_contrast: Color::WHITE,
            backdrop: rgba(2, 6, 23, 0.68),
            switch_thumb: Color::srgb(0xf8fafc),
            tactile_raised: Color::srgb(0x252b38),
            tactile_well: Color::srgb(0x0f1218),
            tactile_edge: Color::srgb(0x64748b),
            focus_ring: Color::srgb(0x93c5fd),
            categories: CategoryPalette {
                fotocopy: CategoryAccent {
                    bg: rgba(59, 130, 246, 0.16),
                    fg: Color::srgb(0x93c5fd),
                    border: rgba(59, 130, 246, 0.32),
                },
                print: CategoryAccent {
                    bg: rgba(99, 102, 241, 0.18),
                    fg: Color::srgb(0xa5b4fc),
                    border: rgba(129, 140, 248, 0.34),
                },
                scan: CategoryAccent {
                    bg: rgba(6, 182, 212, 0.16),
                    fg: Color::srgb(0x67e8f9),
                    border: rgba(34, 211, 238, 0.32),
                },
                jilid: CategoryAccent {
                    bg: rgba(245, 158, 11, 0.16),
                    fg: Color::srgb(0xfcd34d),
                    border: rgba(251, 191, 36, 0.32),
                },
                laminating: CategoryAccent {
                    bg: rgba(16, 185, 129, 0.16),
                    fg: Color::srgb(0x6ee7b7),
                    border: rgba(52, 211, 153, 0.32),
                },
                atk: CategoryAccent {
                    bg: rgba(244, 63, 94, 0.16),
                    fg: Color::srgb(0xfda4af),
                    border: rgba(251, 113, 133, 0.32),
                },
            },
            modules: dark_modules(),
            charts: dark_charts(),
        },
        ThemeId::Malam => ThemeTokens {
            kind: ThemeKind::Dark,
            bg_app: Color::srgb(0x09111e),
            bg_surface: Color::srgb(0x0f1a2e),
            bg_subtle: Color::srgb(0x16233b),
            bg_hover: Color::srgb(0x1d2d4a),
            bg_active: Color::srgb(0x21375c),
            border: Color::srgb(0x233554),
            border_strong: Color::srgb(0x344e78),
            text_primary: Color::srgb(0xeef4ff),
            text_secondary: Color::srgb(0xc7d7f0),
            text_muted: Color::srgb(0x8fa7cc),
            accent: Color::srgb(0x38bdf8),
            accent_hover: Color::srgb(0x7dd3fc),
            accent_solid: Color::srgb(0x0369a1),
            accent_solid_hover: Color::srgb(0x075985),
            accent_soft: rgba(56, 189, 248, 0.16),
            accent_border: rgba(56, 189, 248, 0.36),
            accent_contrast: Color::WHITE,
            accent_kbd_bg: rgba(255, 255, 255, 0.18),
            success: Color::srgb(0x34d399),
            success_soft: rgba(16, 185, 129, 0.14),
            success_border: rgba(52, 211, 153, 0.32),
            success_contrast: Color::srgb(0x042f22),
            warning: Color::srgb(0xfbbf24),
            warning_soft: rgba(245, 158, 11, 0.14),
            warning_border: rgba(251, 191, 36, 0.32),
            danger: Color::srgb(0xfb7185),
            danger_hover: Color::srgb(0xfda4af),
            danger_soft: rgba(244, 63, 94, 0.16),
            danger_border: rgba(251, 113, 133, 0.34),
            danger_solid: Color::srgb(0xbe123c),
            danger_solid_hover: Color::srgb(0x9f1239),
            danger_contrast: Color::WHITE,
            backdrop: rgba(3, 8, 20, 0.72),
            switch_thumb: Color::srgb(0xeef4ff),
            tactile_raised: Color::srgb(0x1d2d4a),
            tactile_well: Color::srgb(0x09111e),
            tactile_edge: Color::srgb(0x718ab2),
            focus_ring: Color::srgb(0x7dd3fc),
            categories: CategoryPalette {
                fotocopy: CategoryAccent {
                    bg: rgba(56, 189, 248, 0.16),
                    fg: Color::srgb(0x7dd3fc),
                    border: rgba(56, 189, 248, 0.34),
                },
                print: CategoryAccent {
                    bg: rgba(129, 140, 248, 0.18),
                    fg: Color::srgb(0xc7d2fe),
                    border: rgba(129, 140, 248, 0.36),
                },
                scan: CategoryAccent {
                    bg: rgba(45, 212, 191, 0.16),
                    fg: Color::srgb(0x5eead4),
                    border: rgba(45, 212, 191, 0.34),
                },
                jilid: CategoryAccent {
                    bg: rgba(251, 191, 36, 0.16),
                    fg: Color::srgb(0xfde68a),
                    border: rgba(251, 191, 36, 0.34),
                },
                laminating: CategoryAccent {
                    bg: rgba(52, 211, 153, 0.16),
                    fg: Color::srgb(0x6ee7b7),
                    border: rgba(52, 211, 153, 0.34),
                },
                atk: CategoryAccent {
                    bg: rgba(251, 113, 133, 0.16),
                    fg: Color::srgb(0xfecdd3),
                    border: rgba(251, 113, 133, 0.34),
                },
            },
            modules: dark_modules(),
            charts: dark_charts(),
        },
    }
}

impl ThemeTokens {
    /// Membangun `rune_kit::Kit` dengan palet semantik dari tema aplikasi ini.
    pub fn to_kit(&self) -> Kit {
        let mut kit = Kit::from_palette_focus(
            PaletteSeed {
                bg: self.bg_app,
                fg: self.text_primary,
                accent: self.accent_solid,
            },
            PaletteFocus::Custom(self.focus_ring),
        );
        kit.c.page = self.bg_app;
        kit.c.bg_base = self.bg_surface;
        kit.c.bg_deep = self.bg_subtle;
        kit.c.layer_01 = self.bg_surface;
        kit.c.layer_02 = self.bg_subtle;
        kit.c.layer_03 = self.bg_hover;
        kit.c.layer_04 = self.bg_active;
        kit.c.bg_accent = self.accent_solid;
        kit.c.text_base = self.text_primary;
        kit.c.text_muted = self.text_secondary;
        kit.c.text_faint = self.text_muted;
        kit.c.text_contrast = self.accent_contrast;
        kit.c.text_accent = self.accent;
        kit.c.submit_fg = self.accent_contrast;
        kit.c.submit_icon = self.accent_contrast;
        kit.c.icon_base = self.text_primary;
        kit.c.icon_muted = self.text_secondary;
        kit.c.icon_faint = self.text_muted;
        kit.c.icon_contrast = self.accent_contrast;
        kit.c.icon_accent = self.accent;
        kit.c.border_muted = self.border;
        kit.c.border_base = self.border;
        kit.c.border_strong = self.border_strong;
        kit.c.border_focus = self.focus_ring;
        kit.c.hover = self.bg_hover;
        kit.c.pressed = self.bg_active;
        kit.c.scrim = self.backdrop;
        kit.c.knob = self.switch_thumb;
        kit.c.knob_on = self.switch_thumb;
        kit.c.success.bg = self.success_soft;
        kit.c.success.fg = self.success;
        kit.c.success.border = self.success_border;
        kit.c.success.icon = self.success;
        kit.c.warning.bg = self.warning_soft;
        kit.c.warning.fg = self.warning;
        kit.c.warning.border = self.warning_border;
        kit.c.warning.icon = self.warning;
        kit.c.danger.bg = self.danger_soft;
        kit.c.danger.fg = self.danger;
        kit.c.danger.border = self.danger_border;
        kit.c.danger.icon = self.danger;
        kit.c.info.bg = self.accent_soft;
        kit.c.info.fg = self.accent;
        kit.c.info.border = self.accent_border;
        kit.c.info.icon = self.accent;
        kit.radius.sm = 6.0;
        kit.radius.md = 8.0;
        kit.radius.lg = 12.0;
        // Bawaan rune-kit meniru tombol macOS (Regular 24px), terlalu pendek untuk meja kasir.
        let size = |height, padding_x| ButtonMetrics {
            height,
            padding_x,
            radius: 6.0,
            icon: 16.0,
        };
        let mut buttons = ButtonMetrics::kit(&kit);
        buttons.mini = size(24.0, 10.0);
        buttons.small = size(30.0, 12.0);
        buttons.regular = size(36.0, 16.0);
        buttons.large = size(44.0, 20.0);
        buttons.extra_large = size(48.0, 24.0);
        kit.metrics.button = Some(buttons);
        // Input dan kontrol segmented setinggi tombol Regular agar sejajar dalam satu baris.
        kit.metrics.field = Some(FieldMetrics {
            height: 36.0,
            large_height: 44.0,
            padding_x: 12.0,
            radius: 6.0,
            ..FieldMetrics::kit(&kit)
        });
        kit.metrics.segmented = Some(SegmentedMetrics {
            height: 36.0,
            radius: 6.0,
            ..SegmentedMetrics::kit(&kit)
        });
        kit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_system_and_explicit_preferences() {
        assert_eq!(ThemePreference::Sistem.resolve(false), ThemeId::Terang);
        assert_eq!(ThemePreference::Sistem.resolve(true), ThemeId::Gelap);
        assert_eq!(
            ThemePreference::Theme(ThemeId::Krem).resolve(true),
            ThemeId::Krem
        );
        assert_eq!(
            ThemePreference::Theme(ThemeId::Malam).resolve(false),
            ThemeId::Malam
        );
    }

    #[test]
    fn lists_light_and_dark_themes() {
        let light = get_themes_by_kind(ThemeKind::Light);
        let dark = get_themes_by_kind(ThemeKind::Dark);
        assert_eq!(light.len(), 2);
        assert_eq!(dark.len(), 2);
        assert_eq!(light[0].name, "Terang");
        assert_eq!(light[1].name, "Krem Hangat");
        assert_eq!(dark[0].name, "Gelap");
        assert_eq!(dark[1].name, "Biru Malam");
    }

    #[test]
    fn theme_tokens_and_kit_preserve_semantics() {
        for def in all_themes() {
            let tokens = theme_tokens(def.id);
            assert_eq!(tokens.kind, def.kind);
            let kit = tokens.to_kit();
            assert_eq!(kit.c.page, tokens.bg_app);
            assert_eq!(kit.c.bg_base, tokens.bg_surface);
            assert_eq!(kit.c.text_base, tokens.text_primary);
            assert_eq!(kit.c.border_focus, tokens.focus_ring);
        }
    }

    fn relative_luminance(c: Color) -> f64 {
        0.2126 * f64::from(c.r) + 0.7152 * f64::from(c.g) + 0.0722 * f64::from(c.b)
    }

    fn contrast_ratio(a: Color, b: Color) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    fn blend_over(fg: Color, bg: Color) -> Color {
        bg.mix(fg, fg.a).alpha(1.0)
    }

    #[test]
    fn module_palettes_meet_contrast_requirements() {
        for def in all_themes() {
            let t = theme_tokens(def.id);
            let card_bg = if t.kind == ThemeKind::Dark {
                t.bg_subtle
            } else {
                t.bg_surface
            };
            assert!(
                contrast_ratio(t.text_primary, card_bg) >= 4.5,
                "teks utama kurang kontras pada tema {}",
                def.slug
            );
            assert!(
                contrast_ratio(t.text_muted, card_bg) >= 4.5,
                "teks deskripsi kurang kontras pada tema {}",
                def.slug
            );

            let mods = [
                ("kasir", t.modules.kasir),
                ("riwayat", t.modules.riwayat),
                ("layanan", t.modules.layanan),
                ("stok", t.modules.stok),
                ("laporan", t.modules.laporan),
                ("pengaturan", t.modules.pengaturan),
            ];
            for (name, mp) in mods {
                assert!(
                    contrast_ratio(Color::WHITE, mp.tile_top) >= 3.0,
                    "ikon putih kurang kontras di tile_top {name} ({})",
                    def.slug
                );
                assert!(
                    contrast_ratio(Color::WHITE, mp.tile_bottom) >= 3.0,
                    "ikon putih kurang kontras di tile_bottom {name} ({})",
                    def.slug
                );
                assert!(
                    contrast_ratio(mp.accent, t.bg_surface) >= 4.5,
                    "aksen {name} kurang kontras di bg_surface ({})",
                    def.slug
                );
                let soft_bg = blend_over(mp.accent_soft, t.bg_surface);
                assert!(
                    contrast_ratio(mp.accent, soft_bg) >= 4.5,
                    "aksen {name} kurang kontras di accent_soft ({})",
                    def.slug
                );
            }
        }
    }
}
