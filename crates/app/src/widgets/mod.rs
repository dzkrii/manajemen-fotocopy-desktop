//! Widget UI bersama untuk seluruh halaman aplikasi Manajemen Fotocopy.

pub mod confirm_dialog;
pub mod empty_state;
pub mod error_banner;
pub mod modal;
pub mod pager;
pub mod toast;

pub use confirm_dialog::ConfirmDialog;
pub use empty_state::EmptyState;
pub use error_banner::{ErrorBanner, ErrorBannerVariant};
pub use modal::Modal;
pub use pager::{Pager, PagerMetrics};
pub use toast::{ToastKind, ToastMessage, ToastQueue};

use rune::{Color, Shadow};
use rune_kit::{ButtonSkin, ButtonVariant, Kit};

use crate::theme::ThemeTokens;

/// Blur nyaris nol: toolkit mengganti warna bayangan ber-blur tepat 0 dengan warna ring tema.
const SHARP: f32 = 0.01;

/// Alas 2px setajam garis yang membuat tombol terasa bisa ditekan (lihat `DESIGN.md`).
fn ledge(color: Color) -> Shadow {
    Shadow {
        y: 2.0,
        blur: SHARP,
        color,
        ..Shadow::default()
    }
}

/// Konstruksi tactile tombol berisi penuh: isi rata, garis terang di atas, dan alas gelap.
fn solid_skin(k: &Kit, fill: Color, hover: Color, ink: Color) -> ButtonSkin {
    let top_highlight = Shadow {
        y: 1.0,
        blur: SHARP,
        color: Color::WHITE.alpha(0.45),
        inset: true,
        ..Shadow::default()
    };
    ButtonSkin::for_variant(k, ButtonVariant::Contrast)
        .fill(fill)
        .sheen(None)
        .shadows(vec![ledge(fill.mix(Color::BLACK, 0.35)), top_highlight])
        .ring(Some((1.0, Color::WHITE.alpha(0.2))))
        .hover(hover)
        .pressed(hover)
        .ink(ink)
        .icon(ink)
        .disabled_opacity(0.5)
}

/// Skin tombol utama (aksi primer) sesuai token tema aktif.
pub fn primary_button_skin(t: &ThemeTokens, k: &Kit) -> ButtonSkin {
    solid_skin(k, t.accent_solid, t.accent_solid_hover, t.accent_contrast)
}

/// Skin tombol destruktif untuk konfirmasi akhir.
pub fn danger_button_skin(t: &ThemeTokens, k: &Kit) -> ButtonSkin {
    solid_skin(k, t.danger_solid, t.danger_solid_hover, t.danger_contrast)
}

/// Skin tombol sekunder dengan garis tepi sesuai token tema aktif.
pub fn secondary_button_skin(t: &ThemeTokens, k: &Kit) -> ButtonSkin {
    ButtonSkin::for_variant(k, ButtonVariant::Outline)
        .fill(t.bg_surface)
        .shadows(vec![ledge(t.border_strong)])
        .hover(t.bg_hover)
        .pressed(t.bg_active)
        .ring(Some((1.0, t.border_strong)))
        .ink(t.text_primary)
        .icon(t.text_primary)
}

/// Skin aksi hapus di baris tabel: bentuk sekunder dengan teks bahaya.
pub fn danger_outline_button_skin(t: &ThemeTokens, k: &Kit) -> ButtonSkin {
    secondary_button_skin(t, k).ink(t.danger).icon(t.danger)
}

/// Skin chip filter. Bukan tombol aksi, jadi tanpa alas; pilihan aktif diberi warna aksen.
pub fn filter_button_skin(t: &ThemeTokens, k: &Kit, active: bool) -> ButtonSkin {
    let (fill, ring, ink) = if active {
        (t.accent_soft, t.accent, t.accent)
    } else {
        (t.bg_surface, t.border_strong, t.text_secondary)
    };
    ButtonSkin::for_variant(k, ButtonVariant::Outline)
        .fill(fill)
        .hover(t.bg_hover)
        .pressed(t.bg_active)
        .ring(Some((1.0, ring)))
        .ink(ink)
        .icon(ink)
}
