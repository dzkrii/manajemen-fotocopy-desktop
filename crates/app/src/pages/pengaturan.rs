//! Halaman Pengaturan, komponen `ThemeSelectorCard`, serta integrasi Info Toko, Pencadangan,
//! dan status Google Drive ke `Backend`.

use std::path::PathBuf;

use chrono::Local;
use fotocopy_core::Host;
use fotocopy_core::backup::{BackupFile, BackupInfo};
use fotocopy_core::google::GoogleStatus;
use fotocopy_core::settings::{Settings, SettingsInput};
use rune::tok::motion;
use rune::{
    ColorScheme, Cx, El, KeyEvent, TextEdit, Tx, col, el, icon, row, spacer, text,
};
use rune_kit::{Badge, BadgeVariant, Button, Callout, CalloutVariant, Field, Kit, TextArea, TextInput};

use crate::backend::UiError;
use crate::format::{format_bytes, format_date_time};
use crate::host::DesktopHost;
use crate::pages::{body_style, info_row, page_header, section_card};
use crate::theme::{
    DEFAULT_DARK_THEME, DEFAULT_LIGHT_THEME, ThemeDefinition, ThemeKind, ThemePreference,
    ThemePreviewPalette, ThemeTokens, get_theme_definition, get_themes_by_kind,
};
use crate::widgets::{
    ConfirmDialog, EmptyState, Pager, PagerMetrics, danger_button_skin, primary_button_skin,
    secondary_button_skin,
};
use crate::{AppState, app_ctx, icons};

const BACKUP_PAGE_SIZE: usize = 6;

/// Sub-state khusus halaman Pengaturan.
pub struct PengaturanState {
    // Informasi toko
    pub store_name: TextEdit,
    pub store_address: TextEdit,
    pub store_phone: TextEdit,
    pub loading_settings: bool,
    pub settings_loaded: bool,
    pub settings_error: Option<UiError>,
    pub form_error: Option<String>,
    pub saving_settings: bool,

    // Pencadangan lokal & ekspor/impor
    pub backups: Vec<BackupFile>,
    pub backup_page: usize,
    pub loading_backups: bool,
    pub backups_error: Option<UiError>,
    pub backing_up_now: bool,
    pub exporting: bool,
    pub importing: bool,
    pub confirm_import_open: bool,
    pub last_backup_action: Option<(String, BackupInfo)>,
    pub export_path_override: Option<PathBuf>,
    pub import_path_override: Option<PathBuf>,

    // Google Drive (status + masuk/keluar)
    pub google_status: Option<GoogleStatus>,
    pub loading_google: bool,
    pub google_error: Option<UiError>,
    pub google_auth_busy: bool,
}

impl Default for PengaturanState {
    fn default() -> Self {
        Self {
            store_name: TextEdit::new("Toko Fotocopy"),
            store_address: TextEdit::new("Jl. Contoh No. 12, Jakarta"),
            store_phone: TextEdit::new("0812-3456-7890"),
            loading_settings: false,
            settings_loaded: false,
            settings_error: None,
            form_error: None,
            saving_settings: false,

            backups: Vec::new(),
            backup_page: 1,
            loading_backups: false,
            backups_error: None,
            backing_up_now: false,
            exporting: false,
            importing: false,
            confirm_import_open: false,
            last_backup_action: None,
            export_path_override: None,
            import_path_override: None,

            google_status: None,
            loading_google: false,
            google_error: None,
            google_auth_busy: false,
        }
    }
}

impl PengaturanState {
    /// Menyinkronkan field form toko dari hasil `Settings` backend.
    pub fn apply_loaded_settings(&mut self, settings: &Settings) {
        self.store_name = TextEdit::new(&settings.store_name);
        self.store_address = TextEdit::new(&settings.store_address);
        self.store_phone = TextEdit::new(&settings.store_phone);
        self.form_error = None;
        self.settings_loaded = true;
    }

    /// Mengembalikan `true` jika ada operasi backup/impor/ekspor yang sedang berjalan.
    pub fn any_backup_busy(&self) -> bool {
        self.backing_up_now || self.exporting || self.importing
    }
}

/// Menangani event keyboard di halaman Pengaturan.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Memuat pengaturan toko, daftar cadangan lokal, dan status Google Drive saat halaman dibuka.
pub fn on_enter(s: &mut AppState) {
    load_settings(s);
    load_backups(s);
    load_google_status(s);
}

/// Memuat pengaturan informasi toko dari `Backend::settings_get`.
pub fn load_settings(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.pengaturan.loading_settings = true;
    s.pengaturan.settings_error = None;

    let started = app_ctx::run_job(
        s,
        "pengaturan.settings_get",
        |b| b.settings_get(),
        |s, _tx, res| {
            s.pengaturan.loading_settings = false;
            match res {
                Ok(settings) => {
                    s.store_name = settings.store_name.clone();
                    s.store_address = settings.store_address.clone();
                    s.store_phone = settings.store_phone.clone();
                    s.pengaturan.apply_loaded_settings(&settings);
                }
                Err(err) => {
                    s.pengaturan.settings_error = Some(err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.loading_settings = false;
    }
}

/// Memvalidasi dan menyimpan informasi toko ke `Backend::settings_save`.
pub fn save_settings(s: &mut AppState, tx: &mut Tx) {
    if s.pengaturan.saving_settings || s.pengaturan.any_backup_busy() {
        return;
    }
    let trimmed_name = s.pengaturan.store_name.text.trim().to_string();
    if trimmed_name.is_empty() {
        s.pengaturan.form_error = Some("Nama toko wajib diisi.".to_string());
        tx.focus("pengaturan-store-name", true);
        return;
    }

    s.pengaturan.form_error = None;
    s.pengaturan.saving_settings = true;
    let input = SettingsInput {
        store_name: trimmed_name,
        store_address: s.pengaturan.store_address.text.trim().to_string(),
        store_phone: s.pengaturan.store_phone.text.trim().to_string(),
    };

    let started = app_ctx::run_job(
        s,
        "pengaturan.settings_save",
        move |b| b.settings_save(input),
        |s, tx, res| {
            s.pengaturan.saving_settings = false;
            match res {
                Ok(saved) => {
                    s.store_name = saved.store_name.clone();
                    s.store_address = saved.store_address.clone();
                    s.store_phone = saved.store_phone.clone();
                    s.pengaturan.apply_loaded_settings(&saved);
                    s.toasts
                        .success("Pengaturan toko disimpan", Some(saved.store_name), tx);
                }
                Err(err) => {
                    s.pengaturan.form_error = Some(err.message.clone());
                    app_ctx::toast_error(s, tx, "Gagal menyimpan pengaturan", &err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.saving_settings = false;
    }
}

/// Memuat daftar cadangan lokal dari `Backend::backup_list`.
pub fn load_backups(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.pengaturan.loading_backups = true;
    s.pengaturan.backups_error = None;

    let started = app_ctx::run_job(
        s,
        "pengaturan.backup_list",
        |b| b.backup_list(),
        |s, _tx, res| {
            s.pengaturan.loading_backups = false;
            match res {
                Ok(list) => {
                    s.pengaturan.backups = list;
                    s.pengaturan.backup_page = 1;
                }
                Err(err) => {
                    s.pengaturan.backups_error = Some(err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.loading_backups = false;
    }
}

/// Membuat cadangan otomatis lokal baru melalui `Backend::backup_create`.
pub fn create_backup_now(s: &mut AppState) {
    if s.pengaturan.any_backup_busy() || s.backend.is_none() {
        return;
    }
    s.pengaturan.backing_up_now = true;

    let started = app_ctx::run_job(
        s,
        "pengaturan.backup_create",
        |b| b.backup_create(),
        |s, tx, res| {
            s.pengaturan.backing_up_now = false;
            match res {
                Ok(created) => {
                    let detail = format!(
                        "{} ({})",
                        created.name,
                        format_bytes(Some(created.size_bytes as f64))
                    );
                    s.toasts.success("Cadangan lokal dibuat", Some(detail), tx);
                    load_backups(s);
                }
                Err(err) => {
                    app_ctx::toast_error(s, tx, "Gagal membuat cadangan", &err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.backing_up_now = false;
    }
}

/// Mengekspor salinan database ke lokasi pilihan pengguna melalui `Host::pick_save_path`.
pub fn export_backup(s: &mut AppState) {
    if s.pengaturan.any_backup_busy() || s.backend.is_none() {
        return;
    }
    s.pengaturan.exporting = true;
    let override_path = s.pengaturan.export_path_override.take();
    let suggested_name = format!("fotocopy-backup-{}.db", Local::now().format("%Y%m%d-%H%M"));

    let started = app_ctx::run_job(
        s,
        "pengaturan.backup_export",
        move |b| {
            let picked = match override_path {
                Some(p) => Some(p),
                None => DesktopHost
                    .pick_save_path(&suggested_name)
                    .map_err(|e| UiError::from(e.to_string()))?,
            };
            let Some(path) = picked else {
                return Ok(None);
            };
            b.backup_export(&path).map(Some)
        },
        |s, tx, res| {
            s.pengaturan.exporting = false;
            match res {
                Ok(Some(info)) => {
                    let detail = format!(
                        "{} ({})",
                        info.path,
                        format_bytes(Some(info.size_bytes as f64))
                    );
                    s.pengaturan.last_backup_action =
                        Some(("Diekspor ke file".to_string(), info));
                    s.toasts.success("Cadangan berhasil diekspor", Some(detail), tx);
                }
                Ok(None) => {
                    s.toasts.info("Ekspor cadangan dibatalkan.", None, tx);
                }
                Err(err) => {
                    app_ctx::toast_error(s, tx, "Gagal mengekspor cadangan", &err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.exporting = false;
    }
}

/// Memulihkan database dari file cadangan setelah konfirmasi `ConfirmDialog`.
pub fn confirm_import_backup(s: &mut AppState) {
    if s.pengaturan.importing {
        return;
    }
    if s.backend.is_none() {
        s.pengaturan.confirm_import_open = false;
        return;
    }
    s.pengaturan.importing = true;
    let override_path = s.pengaturan.import_path_override.take();

    let started = app_ctx::run_job(
        s,
        "pengaturan.backup_import",
        move |b| {
            let picked = match override_path {
                Some(p) => Some(p),
                None => rfd::FileDialog::new()
                    .add_filter("Database SQLite", &["db", "sqlite", "sqlite3"])
                    .pick_file(),
            };
            let Some(path) = picked else {
                return Ok(None);
            };
            b.backup_import(&path).map(Some)
        },
        |s, tx, res| {
            s.pengaturan.importing = false;
            s.pengaturan.confirm_import_open = false;
            match res {
                Ok(Some(info)) => {
                    let detail = format!(
                        "Cadangan pengaman otomatis telah dibuat. ({})",
                        format_bytes(Some(info.size_bytes as f64))
                    );
                    s.pengaturan.last_backup_action =
                        Some(("Dipulihkan dari file".to_string(), info));
                    s.toasts
                        .success("Data berhasil dipulihkan dari file", Some(detail), tx);
                    on_enter(s);
                }
                Ok(None) => {
                    s.toasts.info("Pemulihan dari file dibatalkan.", None, tx);
                }
                Err(err) => {
                    app_ctx::toast_error(s, tx, "Gagal memulihkan dari file", &err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.importing = false;
        s.pengaturan.confirm_import_open = false;
    }
}

/// Memuat status koneksi Google Drive melalui `Backend::google_status`.
pub fn load_google_status(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.pengaturan.loading_google = true;
    s.pengaturan.google_error = None;

    let started = app_ctx::run_job(
        s,
        "pengaturan.google_status",
        |b| b.google_status(),
        |s, _tx, res| {
            s.pengaturan.loading_google = false;
            match res {
                Ok(status) => {
                    s.pengaturan.google_status = Some(status);
                }
                Err(err) => {
                    s.pengaturan.google_error = Some(err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.loading_google = false;
    }
}

/// Memulai proses masuk OAuth Google Drive di thread latar (`run_background`).
pub fn sign_in_google(s: &mut AppState) {
    if s.pengaturan.google_auth_busy || s.pengaturan.any_backup_busy() || s.backend.is_none() {
        return;
    }
    s.pengaturan.google_auth_busy = true;
    s.pengaturan.google_error = None;

    let started = app_ctx::run_job(
        s,
        "pengaturan.google_auth",
        |b| b.google_sign_in(),
        |s, tx, res| {
            s.pengaturan.google_auth_busy = false;
            match res {
                Ok(status) => {
                    let email = status.email.clone();
                    s.pengaturan.google_status = Some(status);
                    s.toasts.success("Berhasil masuk ke Google Drive", email, tx);
                }
                Err(err) => {
                    app_ctx::toast_error(s, tx, "Gagal masuk dengan Google", &err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.google_auth_busy = false;
    }
}

/// Keluar dari akun Google Drive di thread latar (`run_background`).
pub fn sign_out_google(s: &mut AppState) {
    if s.pengaturan.google_auth_busy || s.pengaturan.any_backup_busy() || s.backend.is_none() {
        return;
    }
    s.pengaturan.google_auth_busy = true;

    let started = app_ctx::run_job(
        s,
        "pengaturan.google_auth",
        |b| b.google_sign_out(),
        |s, tx, res| {
            s.pengaturan.google_auth_busy = false;
            match res {
                Ok(status) => {
                    s.pengaturan.google_status = Some(status);
                    s.toasts.info("Keluar dari Google Drive", None, tx);
                }
                Err(err) => {
                    app_ctx::toast_error(s, tx, "Gagal keluar dari Google Drive", &err);
                }
            }
            true
        },
    );
    if !started {
        s.pengaturan.google_auth_busy = false;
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

fn loading_box(key: &str, message: &str, t: &ThemeTokens) -> El {
    el()
        .key(key)
        .role("status")
        .w_full()
        .padding(20.0)
        .center()
        .radius(8.0)
        .fill(t.bg_subtle)
        .border(1.0, t.border)
        .child(
            text(message)
                .font(body_style(13.5, 500.0))
                .color(t.text_muted),
        )
}

fn store_info_card(s: &AppState, t: &ThemeTokens, k: &Kit) -> El {
    let p = &s.pengaturan;
    let disabled = p.saving_settings || p.any_backup_busy();

    let header = row()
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
                    text("Informasi Toko")
                        .font(body_style(17.0, 700.0))
                        .color(t.text_primary),
                )
                .child(
                    text("Ditampilkan pada bilah navigasi dan identitas aplikasi kasir.")
                        .font(body_style(13.5, 400.0))
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );

    let mut card = section_card(t, k)
        .key("pengaturan-info-toko-card")
        .child(header);

    if let Some(err) = &p.settings_error {
        card = card.child(
            app_ctx::error_banner(
                "pengaturan-settings-error",
                "Gagal memuat informasi toko",
                err,
            )
            .on_retry(|s: &mut AppState| load_settings(s))
            .build(t, k),
        );
    } else if p.loading_settings {
        card = card.child(loading_box(
            "pengaturan-settings-loading",
            "Memuat pengaturan toko…",
            t,
        ));
    } else {
        let name_field = Field::new()
            .label("Nama toko")
            .control(
                TextInput::new(&p.store_name)
                    .label("Nama toko")
                    .placeholder("Contoh: Fotocopy Berkah Jaya")
                    .width(None)
                    .invalid(p.form_error.is_some())
                    .disabled(disabled)
                    .on_edit(|s: &mut AppState| &mut s.pengaturan.store_name)
                    .on_change(|s: &mut AppState, _| s.pengaturan.form_error = None)
                    .on_submit(|s: &mut AppState, tx: &mut Tx| save_settings(s, tx))
                    .build(k)
                    .key("pengaturan-store-name"),
            )
            .error_opt(p.form_error.as_deref())
            .build(k);

        let address_field = Field::new()
            .label("Alamat toko (opsional)")
            .control(
                TextArea::new(&p.store_address)
                    .label("Alamat toko")
                    .placeholder("Contoh: Jl. Ahmad Yani No. 45, Bandung")
                    .width(None)
                    .rows(2)
                    .return_inserts_newline(true)
                    .disabled(disabled)
                    .on_edit(|s: &mut AppState| &mut s.pengaturan.store_address)
                    .build(k)
                    .key("pengaturan-store-address"),
            )
            .build(k);

        let phone_field = Field::new()
            .label("Telepon / WhatsApp (opsional)")
            .control(
                TextInput::new(&p.store_phone)
                    .label("Telepon / WhatsApp")
                    .placeholder("Contoh: 0812-3456-7890")
                    .width(None)
                    .disabled(disabled)
                    .on_edit(|s: &mut AppState| &mut s.pengaturan.store_phone)
                    .on_submit(|s: &mut AppState, tx: &mut Tx| save_settings(s, tx))
                    .build(k)
                    .key("pengaturan-store-phone"),
            )
            .build(k);

        let save_label = if p.saving_settings {
            "Menyimpan…"
        } else {
            "Simpan info toko"
        };
        let save_btn = Button::new(save_label)
            .skin(primary_button_skin(t, k))
            .icon(&icons::CHECK)
            .disabled(disabled)
            .on_press(|s: &mut AppState, tx: &mut Tx| save_settings(s, tx))
            .build(k)
            .key("pengaturan-save-settings-btn");

        card = card
            .child(name_field)
            .child(address_field)
            .child(phone_field)
            .child(row().w_full().justify_end().child(save_btn));
    }

    card
}

fn backup_section_card(s: &AppState, t: &ThemeTokens, k: &Kit) -> El {
    let p = &s.pengaturan;
    let busy = p.any_backup_busy();

    let export_btn = Button::new(if p.exporting {
        "Menyimpan…"
    } else {
        "Simpan cadangan ke file…"
    })
    .skin(secondary_button_skin(t, k))
    .icon(&icons::DOWNLOAD)
    .disabled(busy)
    .on_press(|s: &mut AppState| export_backup(s))
    .build(k)
    .key("pengaturan-export-btn");

    let import_btn = Button::new(if p.importing {
        "Memulihkan…"
    } else {
        "Pulihkan dari file…"
    })
    .skin(danger_button_skin(t, k))
    .icon(&icons::UPLOAD)
    .disabled(busy)
    .on_press(|s: &mut AppState| s.pengaturan.confirm_import_open = true)
    .build(k)
    .key("pengaturan-import-btn");

    let backup_now_btn = Button::new(if p.backing_up_now {
        "Mencadangkan…"
    } else {
        "Buat backup sekarang"
    })
    .skin(secondary_button_skin(t, k))
    .icon(&icons::DATABASE)
    .disabled(busy || p.loading_backups)
    .on_press(|s: &mut AppState| create_backup_now(s))
    .build(k)
    .key("pengaturan-backup-now-btn");

    let mut card = section_card(t, k)
        .key("pengaturan-pencadangan-card")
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
                            row()
                                .gap(8.0)
                                .items_center()
                                .child(
                                    text("Pencadangan Lokal")
                                        .font(body_style(17.0, 700.0))
                                        .color(t.text_primary),
                                )
                                .child(
                                    Badge::new(p.backups.len().to_string())
                                        .variant(BadgeVariant::Neutral)
                                        .build(k),
                                ),
                        )
                        .child(
                            text("Simpan atau pulihkan database SQLite, serta kelola hingga 14 cadangan otomatis terbaru.")
                                .font(body_style(13.5, 400.0))
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                )
                .child(backup_now_btn),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(export_btn)
                .child(import_btn),
        )
        .child(
            text("Saat memulihkan dari file, seluruh data saat ini diganti dan sistem membuat cadangan pengaman otomatis terlebih dahulu.")
                .font(body_style(12.5, 400.0))
                .color(t.text_muted)
                .wrap(),
        );

    if let Some((label, info)) = &p.last_backup_action {
        card = card.child(
            col()
                .key("pengaturan-last-backup-action")
                .w_full()
                .padding(12.0)
                .gap(4.0)
                .radius(8.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(
                    text(label)
                        .font(body_style(13.0, 600.0))
                        .color(t.text_primary),
                )
                .child(
                    text(&info.path)
                        .font(body_style(12.0, 400.0))
                        .color(t.text_secondary)
                        .wrap_anywhere(),
                )
                .child(
                    text(format!(
                        "{} • {}",
                        format_bytes(Some(info.size_bytes as f64)),
                        format_date_time(&info.created_at)
                    ))
                    .font(body_style(12.0, 500.0))
                    .color(t.text_muted),
                ),
        );
    }

    if let Some(err) = &p.backups_error {
        card = card.child(
            app_ctx::error_banner(
                "pengaturan-backups-error",
                "Gagal memuat cadangan lokal",
                err,
            )
            .on_retry(|s: &mut AppState| load_backups(s))
            .build(t, k),
        );
    } else if p.loading_backups {
        card = card.child(loading_box(
            "pengaturan-backups-loading",
            "Memuat daftar cadangan lokal…",
            t,
        ));
    } else if p.backups.is_empty() {
        let empty_action = Button::new("Buat backup sekarang")
            .skin(secondary_button_skin(t, k))
            .icon(&icons::DATABASE)
            .disabled(busy)
            .on_press(|s: &mut AppState| create_backup_now(s))
            .build(k)
            .key("pengaturan-empty-backup-btn");
        card = card.child(
            EmptyState::new("Belum ada cadangan lokal")
                .key("pengaturan-backups-empty")
                .description(
                    "Pilih \"Buat backup sekarang\" untuk membuat salinan database lokal pertama.",
                )
                .action(empty_action)
                .build(t),
        );
    } else {
        let m = PagerMetrics::compute(p.backup_page, p.backups.len(), BACKUP_PAGE_SIZE);
        let visible = m.slice(&p.backups);
        let list = col()
            .key("pengaturan-backup-list")
            .w_full()
            .gap(8.0)
            .children(visible.iter().map(|b| {
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap(12.0)
                    .padding(12.0)
                    .radius(8.0)
                    .fill(t.bg_subtle)
                    .border(1.0, t.border)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(&b.name)
                                    .font(body_style(13.5, 600.0))
                                    .color(t.text_primary)
                                    .truncate(),
                            )
                            .child(
                                text(format_date_time(&b.created_at))
                                    .font(body_style(12.0, 400.0))
                                    .color(t.text_muted),
                            ),
                    )
                    .child(
                        text(format_bytes(Some(b.size_bytes as f64)))
                            .font(body_style(13.0, 600.0))
                            .color(t.text_secondary),
                    )
            }));
        card = card.child(list);
        if let Some(pager) = Pager::new(
            "pengaturan-backup-pager",
            m.page,
            p.backups.len(),
            BACKUP_PAGE_SIZE,
            "cadangan",
        )
        .on_page(|s: &mut AppState, page, _| s.pengaturan.backup_page = page)
        .build(t, k)
        {
            card = card.child(pager);
        }
    }

    card
}

fn google_drive_card(s: &AppState, t: &ThemeTokens, k: &Kit) -> El {
    let p = &s.pengaturan;
    let status_badge = match &p.google_status {
        Some(st) if !st.configured => Badge::new("Belum aktif").variant(BadgeVariant::Neutral),
        Some(st) if st.signed_in => Badge::new("Terhubung").variant(BadgeVariant::Success),
        Some(_) => Badge::new("Belum masuk").variant(BadgeVariant::Neutral),
        None => Badge::new("Memeriksa…").variant(BadgeVariant::Neutral),
    };

    let mut card = section_card(t, k)
        .key("pengaturan-google-card")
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
                            text("Cadangan Google Drive")
                                .font(body_style(17.0, 700.0))
                                .color(t.text_primary),
                        )
                        .child(
                            text("Status koneksi akun Google Drive untuk pencadangan cloud otomatis.")
                                .font(body_style(13.5, 400.0))
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                )
                .child(status_badge.build(k)),
        );

    if let Some(err) = &p.google_error {
        card = card.child(
            app_ctx::error_banner(
                "pengaturan-google-error",
                "Gagal memeriksa status Google Drive",
                err,
            )
            .on_retry(|s: &mut AppState| load_google_status(s))
            .build(t, k),
        );
    } else if p.loading_google && p.google_status.is_none() {
        card = card.child(loading_box(
            "pengaturan-google-loading",
            "Memeriksa status Google Drive…",
            t,
        ));
    } else if let Some(st) = &p.google_status {
        if !st.configured {
            let disabled_btn = Button::new("Masuk dengan Google")
                .skin(secondary_button_skin(t, k))
                .icon(&icons::CLOUD)
                .disabled(true)
                .build(k)
                .key("pengaturan-google-signin-disabled");
            card = card
                .child(
                    Callout::new()
                        .variant(CalloutVariant::Info)
                        .title("Fitur belum aktif di versi ini")
                        .description("Cadangan Google Drive belum dikonfigurasi pada pemasangan ini. Anda tetap dapat membuat dan mengekspor cadangan lokal di atas.")
                        .build(k),
                )
                .child(row().w_full().child(disabled_btn));
        } else if !st.signed_in {
            let signin_label = if p.google_auth_busy {
                "Menunggu persetujuan di browser…"
            } else {
                "Masuk dengan Google"
            };
            let signin_btn = Button::new(signin_label)
                .skin(secondary_button_skin(t, k))
                .icon(&icons::CLOUD)
                .disabled(p.google_auth_busy || p.any_backup_busy())
                .on_press(|s: &mut AppState| sign_in_google(s))
                .build(k)
                .key("pengaturan-google-signin-btn");
            card = card.child(row().w_full().child(signin_btn));
        } else {
            let signout_label = if p.google_auth_busy {
                "Keluar…"
            } else {
                "Keluar"
            };
            let signout_btn = Button::new(signout_label)
                .skin(secondary_button_skin(t, k))
                .icon(&icons::LOGOUT)
                .disabled(p.google_auth_busy || p.any_backup_busy())
                .on_press(|s: &mut AppState| sign_out_google(s))
                .build(k)
                .key("pengaturan-google-signout-btn");
            card = card
                .child(info_row(
                    "Akun terhubung",
                    st.email.as_deref().unwrap_or("Akun Google"),
                    t,
                ))
                .child(info_row(
                    "Cadangan otomatis harian",
                    if st.auto_backup { "Aktif" } else { "Nonaktif" },
                    t,
                ));
            if let Some(last_at) = &st.last_cloud_backup_at {
                card = card.child(info_row("Cadangan cloud terakhir", &format_date_time(last_at), t));
            }
            card = card.child(row().w_full().justify_end().child(signout_btn));
        }
    } else {
        card = card.child(loading_box(
            "pengaturan-google-idle",
            "Status Google Drive belum dimuat.",
            t,
        ));
    }

    card
}

/// Merender halaman Pengaturan.
pub fn view(
    s: &AppState,
    cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let cx_dark = cx.system_dark();
    let p = &s.pengaturan;

    let reload_btn = Button::new("Muat ulang")
        .skin(secondary_button_skin(t, k))
        .icon(&icons::REFRESH)
        .disabled(p.loading_settings || p.loading_backups || p.any_backup_busy() || s.backend.is_none())
        .on_press(|s: &mut AppState| on_enter(s))
        .build(k)
        .key("pengaturan-reload-btn");

    ConfirmDialog::new(
        "pengaturan-confirm-import",
        "Pulihkan data dari file?",
        "Seluruh data transaksi, layanan, stok, dan pengaturan saat ini akan diganti dengan data dari file cadangan yang dipilih. Sistem akan membuat cadangan pengaman dari database saat ini secara otomatis sebelum menimpa data.",
    )
    .open(p.confirm_import_open)
    .danger(true)
    .busy(p.importing)
    .confirm_label("Pilih file & pulihkan")
    .cancel_label("Batal")
    .on_confirm(|s: &mut AppState| confirm_import_backup(s))
    .on_cancel(|s: &mut AppState| {
        if !s.pengaturan.importing {
            s.pengaturan.confirm_import_open = false;
        }
    })
    .build(t, k, overlays);

    col()
        .key("page-pengaturan")
        .w_full()
        .gap(20.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap(16.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(page_header(
                            "Pengaturan",
                            "Kelola tampilan aplikasi, informasi toko, dan pencadangan data.",
                            t,
                        )),
                )
                .child(reload_btn),
        )
        .child(theme_selector_card(s, cx_dark, t, k))
        .child(store_info_card(s, t, k))
        .child(backup_section_card(s, t, k))
        .child(google_drive_card(s, t, k))
        .child(crate::update_ui::pengaturan_update_card(s, t, k))
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    use crate::app_with_temp_backend;
    use crate::backend::Backend;
    use crate::pages::NavPage;
    use crate::{AppState, app_ctx};

    static TEST_BACKUP_MUTEX: Mutex<()> = Mutex::new(());

    #[track_caller]
    fn wait_until(rt: &mut Runtime<AppState>, mut cond: impl FnMut(&AppState) -> bool) {
        for _ in 0..300 {
            rt.frame(0.016);
            if cond(&rt.state) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!(
            "timeout menunggu kondisi state pada test headless: loading_settings={}, settings_loaded={}, settings_error={:?}, loading_backups={}, backups_len={}, backing_up_now={}, exporting={}, importing={}, google_status_some={}, google_error={:?}, form_error={:?}, store_name={:?}",
            rt.state.pengaturan.loading_settings,
            rt.state.pengaturan.settings_loaded,
            rt.state.pengaturan.settings_error,
            rt.state.pengaturan.loading_backups,
            rt.state.pengaturan.backups.len(),
            rt.state.pengaturan.backing_up_now,
            rt.state.pengaturan.exporting,
            rt.state.pengaturan.importing,
            rt.state.pengaturan.google_status.is_some(),
            rt.state.pengaturan.google_error,
            rt.state.pengaturan.form_error,
            rt.state.store_name,
        );
    }

    fn click_key(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("elemen dengan key '{key}' harus ada"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    #[test]
    fn headless_pengaturan_memuat_menyimpan_dan_memuat_ulang() {
        let _guard = TEST_BACKUP_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Pengaturan).unwrap();
        let mut rt = app.headless_runtime_with_on_ready((1160.0, 1600.0), Env::default());
        rt.frame(0.0);

        wait_until(&mut rt, |s| {
            s.pengaturan.settings_loaded
                && !s.pengaturan.loading_backups
                && s.pengaturan.google_status.is_some()
        });
        assert_eq!(rt.state.pengaturan.store_name.text, "Toko Fotocopy");
        assert!(rt.find("pengaturan-store-name").is_some());
        assert!(rt.find("pengaturan-google-card").is_some());

        // Validasi nama kosong tidak memanggil backend.
        rt.update(|s, _| {
            s.pengaturan.store_name = rune::TextEdit::new("   ");
        });
        rt.frame(0.016);
        click_key(&mut rt, "pengaturan-save-settings-btn");
        assert_eq!(
            rt.state.pengaturan.form_error.as_deref(),
            Some("Nama toko wajib diisi.")
        );

        // Isi nama toko melalui fokus + ketik, lalu simpan ke backend.
        rt.update(|s, _| {
            s.pengaturan.store_name = rune::TextEdit::new("");
            s.pengaturan.store_address = rune::TextEdit::new("Jl. Merdeka No. 99");
            s.pengaturan.store_phone = rune::TextEdit::new("0811-2233-4455");
        });
        rt.frame(0.016);
        click_key(&mut rt, "pengaturan-store-name");
        for ch in "Fotocopy Sejahtera".chars() {
            rt.key(KeyEvent {
                key: Key::Text(ch.to_string()),
                mods: Mods::default(),
            });
        }
        rt.frame(0.016);
        assert_eq!(rt.state.pengaturan.store_name.text, "Fotocopy Sejahtera");

        click_key(&mut rt, "pengaturan-save-settings-btn");
        wait_until(&mut rt, |s| {
            !s.pengaturan.saving_settings && s.store_name == "Fotocopy Sejahtera"
        });
        assert!(!rt.state.toasts.is_empty());

        // Pastikan tersimpan di SQLite dan termuat kembali pada instance Runtime/Backend baru.
        let persisted = backend.settings_get().unwrap();
        assert_eq!(persisted.store_name, "Fotocopy Sejahtera");
        assert_eq!(persisted.store_address, "Jl. Merdeka No. 99");
        assert_eq!(persisted.store_phone, "0811-2233-4455");

        let (app2, _) = app_with_temp_backend(dir.path(), NavPage::Pengaturan).unwrap();
        let mut rt2 = app2.headless_runtime_with_on_ready((1160.0, 1600.0), Env::default());
        rt2.frame(0.0);
        wait_until(&mut rt2, |s| s.pengaturan.settings_loaded);
        assert_eq!(rt2.state.pengaturan.store_name.text, "Fotocopy Sejahtera");
        assert_eq!(
            rt2.state.pengaturan.store_address.text,
            "Jl. Merdeka No. 99"
        );
    }

    #[test]
    fn headless_pengaturan_kegagalan_memunculkan_error_banner_dan_coba_lagi() {
        let _guard = TEST_BACKUP_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app_with_temp_backend(dir.path(), NavPage::Pengaturan).unwrap();

        // Rusak tabel settings sebelum on_ready memuatnya.
        {
            let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
            conn.execute("ALTER TABLE settings RENAME TO settings_bak", [])
                .unwrap();
        }

        let mut rt = app.headless_runtime_with_on_ready((1160.0, 1600.0), Env::default());
        rt.frame(0.0);
        wait_until(&mut rt, |s| {
            !s.pengaturan.loading_settings && s.pengaturan.settings_error.is_some()
        });
        assert!(rt.find("pengaturan-settings-error").is_some());
        assert!(rt.find("pengaturan-settings-error-retry").is_some());

        // Pulihkan tabel settings lalu tekan "Coba lagi".
        {
            let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
            conn.execute("ALTER TABLE settings_bak RENAME TO settings", [])
                .unwrap();
        }
        click_key(&mut rt, "pengaturan-settings-error-retry");
        wait_until(&mut rt, |s| {
            !s.pengaturan.loading_settings && s.pengaturan.settings_loaded
        });
        assert!(rt.state.pengaturan.settings_error.is_none());
        assert!(rt.find("pengaturan-settings-error").is_none());
        assert!(rt.find("pengaturan-store-name").is_some());
    }

    #[test]
    fn headless_sequence_guard_mengabaikan_hasil_usang() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app_with_temp_backend(dir.path(), NavPage::Pengaturan).unwrap();
        let mut rt = app.headless_runtime((1160.0, 1600.0), Env::default());
        rt.frame(0.0);

        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();

        // Pekerjaan 1 (usang): diblokir sampai pekerjaan 2 selesai.
        rt.update(move |s, _| {
            let started = app_ctx::run_job(
                s,
                "uji.seq_guard",
                move |_| {
                    entered_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                    Ok("nilai-usang")
                },
                |s, _tx, res| {
                    if let Ok(val) = res {
                        s.store_name = val.to_string();
                    }
                    true
                },
            );
            assert!(started);
        });
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();

        // Pekerjaan 2 (terbaru): langsung selesai dan menerapkan "nilai-terbaru".
        rt.update(|s, _| {
            let started = app_ctx::run_job(
                s,
                "uji.seq_guard",
                |_| Ok("nilai-terbaru"),
                |s, _tx, res| {
                    if let Ok(val) = res {
                        s.store_name = val.to_string();
                    }
                    true
                },
            );
            assert!(started);
        });
        wait_until(&mut rt, |s| s.store_name == "nilai-terbaru");

        // Lepaskan pekerjaan 1 dan pastikan hasilnya diabaikan.
        release_tx.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        rt.frame(0.016);
        assert_eq!(rt.state.store_name, "nilai-terbaru");
    }

    #[test]
    fn headless_backup_create_ekspor_dan_impor_dengan_konfirmasi() {
        let _guard = TEST_BACKUP_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
        backend
            .settings_save(fotocopy_core::settings::Settings {
                store_name: "Toko Asli".to_string(),
                store_address: "Jl. Lama".to_string(),
                store_phone: "0800".to_string(),
            })
            .unwrap();

        // Gunakan `headless_runtime` (tanpa startup auto-backup latar) lalu klik navigasi Pengaturan.
        let mut rt = app.headless_runtime((1160.0, 1600.0), Env::default());
        rt.frame(0.0);
        click_key(&mut rt, "nav-pengaturan");
        wait_until(&mut rt, |s| {
            s.pengaturan.settings_loaded && !s.pengaturan.loading_backups
        });
        assert_eq!(rt.state.pengaturan.store_name.text, "Toko Asli");

        // Buat cadangan lokal sekarang.
        click_key(&mut rt, "pengaturan-backup-now-btn");
        wait_until(&mut rt, |s| {
            !s.pengaturan.backing_up_now && !s.pengaturan.loading_backups && !s.pengaturan.backups.is_empty()
        });
        assert!(rt.find("pengaturan-backup-list").is_some());

        // Ekspor ke berkas sementara.
        let export_file = dir.path().join("ekspor-uji.db");
        let export_for_state = export_file.clone();
        rt.update(move |s, _| {
            s.pengaturan.export_path_override = Some(export_for_state);
        });
        click_key(&mut rt, "pengaturan-export-btn");
        wait_until(&mut rt, |s| {
            !s.pengaturan.exporting && s.pengaturan.last_backup_action.is_some()
        });
        assert!(export_file.exists());

        // Ubah nama toko di DB, lalu pulihkan lewat ConfirmDialog impor.
        backend
            .settings_save(fotocopy_core::settings::Settings {
                store_name: "Toko Sementara".to_string(),
                store_address: "".to_string(),
                store_phone: "".to_string(),
            })
            .unwrap();
        let import_for_state = export_file;
        rt.update(move |s, _| {
            s.pengaturan.import_path_override = Some(import_for_state);
        });
        click_key(&mut rt, "pengaturan-import-btn");
        assert!(rt.state.pengaturan.confirm_import_open);
        assert!(rt.find("pengaturan-confirm-import-confirm").is_some());

        click_key(&mut rt, "pengaturan-confirm-import-confirm");
        wait_until(&mut rt, |s| {
            !s.pengaturan.importing
                && !s.pengaturan.confirm_import_open
                && s.pengaturan.store_name.text == "Toko Asli"
        });
        let reloaded = Backend::open(dir.path()).unwrap().settings_get().unwrap();
        assert_eq!(reloaded.store_name, "Toko Asli");
    }
}
