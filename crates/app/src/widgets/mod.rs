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

use rune_kit::{ButtonSkin, ButtonVariant, Kit};

use crate::theme::ThemeTokens;

/// Skin tombol utama (aksi primer) sesuai token tema aktif.
pub fn primary_button_skin(t: &ThemeTokens, k: &Kit) -> ButtonSkin {
    ButtonSkin::for_variant(k, ButtonVariant::Contrast)
        .fill(t.accent_solid)
        .hover(t.accent_solid_hover)
        .pressed(t.accent_solid_hover)
        .ink(t.accent_contrast)
        .icon(t.accent_contrast)
}

/// Skin tombol destruktif (aksi berbahaya) sesuai token tema aktif.
pub fn danger_button_skin(t: &ThemeTokens, k: &Kit) -> ButtonSkin {
    ButtonSkin::for_variant(k, ButtonVariant::Contrast)
        .fill(t.danger_solid)
        .hover(t.danger_solid_hover)
        .pressed(t.danger_solid_hover)
        .ink(t.danger_contrast)
        .icon(t.danger_contrast)
}

/// Skin tombol sekunder dengan garis tepi sesuai token tema aktif.
pub fn secondary_button_skin(t: &ThemeTokens, k: &Kit) -> ButtonSkin {
    ButtonSkin::for_variant(k, ButtonVariant::Outline)
        .fill(t.bg_surface)
        .hover(t.bg_hover)
        .pressed(t.bg_active)
        .ring(Some((1.0, t.border_strong)))
        .ink(t.text_primary)
        .icon(t.text_primary)
}
