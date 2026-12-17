//! Kerangka aplikasi desktop Manajemen Fotocopy berbasis Rune.

#![forbid(unsafe_code)]

pub mod app_ctx;
pub mod backend;
pub mod charts;
pub mod format;
pub mod kasir_logic;
pub mod report_agg;
pub mod host;
pub mod icons;
pub mod pages;
pub mod theme;
pub mod widgets;

use std::path::Path;
use std::sync::Arc;

use rune::{
    App, AppHandle, AppSpec, Cx, El, ScrollSpec, TextStyle, Tx, col, el, icon, row, spacer, text,
};

use crate::app_ctx::JobTracker;
use crate::backend::{Backend, UiError};
use crate::pages::kasir::KasirState;
use crate::pages::laporan::LaporanState;
use crate::pages::layanan::LayananState;
use crate::pages::pengaturan::PengaturanState;
use crate::pages::riwayat::RiwayatState;
use crate::pages::stok::StokState;
use crate::pages::{NavPage, handle_key, navigate_to, on_enter_page, render_active_page};
use crate::theme::{ThemeId, ThemePreference, ThemeTokens, theme_tokens};
use crate::widgets::{
    ConfirmDialog, EmptyState, ErrorBanner, ErrorBannerVariant, Pager, ToastKind, ToastQueue,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WidgetPreview {
    ConfirmDialog,
    Pager,
}

/// State global aplikasi; setiap halaman menyimpan sub-statenya di modul halamannya masing-masing.
pub struct AppState {
    pub active_page: NavPage,
    pub theme_pref: ThemePreference,
    pub system_dark_override: Option<bool>,
    pub store_name: String,
    pub store_address: String,
    pub store_phone: String,
    pub toasts: ToastQueue,
    pub backend: Option<Arc<Backend>>,
    pub app_handle: Option<AppHandle<AppState>>,
    pub db_error: Option<UiError>,
    pub jobs: JobTracker,
    pub kasir: KasirState,
    pub riwayat: RiwayatState,
    pub layanan: LayananState,
    pub stok: StokState,
    pub laporan: LaporanState,
    pub pengaturan: PengaturanState,
    widget_preview: Option<WidgetPreview>,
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
            toasts: ToastQueue::new(),
            backend: None,
            app_handle: None,
            db_error: None,
            jobs: JobTracker::default(),
            kasir: KasirState::default(),
            riwayat: RiwayatState::default(),
            layanan: LayananState::default(),
            stok: StokState::default(),
            laporan: LaporanState::default(),
            pengaturan: PengaturanState::default(),
            widget_preview: None,
        }
    }
}

impl AppState {
    /// Konstruktor state dengan [`Backend`] aktif dan [`AppHandle`] untuk pemanggilan pekerjaan latar.
    pub fn with_backend(backend: Arc<Backend>, handle: AppHandle<AppState>) -> Self {
        Self {
            backend: Some(backend),
            app_handle: Some(handle),
            ..Self::default()
        }
    }

    pub fn effective_system_dark(&self, cx_dark: bool) -> bool {
        self.system_dark_override.unwrap_or(cx_dark)
    }

    pub fn resolved_theme_id(&self, cx_dark: bool) -> ThemeId {
        self.theme_pref.resolve(self.effective_system_dark(cx_dark))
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
            navigate_to(s, page, tx);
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
            el()
                .size(34.0, 34.0)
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
                .child(text("atau").font(TextStyle::new(11.0, 400.0)).color(t.text_muted))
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

fn render_widget_preview(
    preview: WidgetPreview,
    t: &ThemeTokens,
    k: &rune_kit::Kit,
    overlays: &mut Vec<El>,
) -> Option<El> {
    match preview {
        WidgetPreview::ConfirmDialog => {
            ConfirmDialog::new(
                "preview-confirm",
                "Batalkan Transaksi #TRX-20261217-004?",
                "Transaksi yang dibatalkan akan mengembalikan stok bahan terkait dan tercatat di riwayat.",
            )
            .open(true)
            .danger(true)
            .confirm_label("Ya, Batalkan")
            .cancel_label("Kembali")
            .build(t, k, overlays);
            None
        }
        WidgetPreview::Pager => {
            let mut card = col()
                .key("preview-pager-panel")
                .w_full()
                .gap(16.0)
                .padding(20.0)
                .radius(10.0)
                .fill(t.bg_surface)
                .border(1.0, t.border)
                .child(
                    text("Pratinjau Widget Bersama")
                        .font(TextStyle::new(17.0, 700.0))
                        .color(t.text_primary),
                )
                .child(
                    ErrorBanner::new("Koneksi cadangan belum terhubung. Data lokal tetap aman.")
                        .title("Peringatan Sinkronisasi")
                        .on_retry(|_: &mut AppState| {})
                        .build(t, k),
                )
                .child(
                    EmptyState::new("Belum ada transaksi pada filter ini")
                        .description("Ubah rentang tanggal atau buat transaksi baru di halaman Kasir.")
                        .build(t),
                );
            if let Some(pager) = Pager::new("preview-pager", 2, 47, 10, "transaksi").build(t, k) {
                card = card.child(pager);
            }
            Some(card)
        }
    }
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let cx_dark = cx.system_dark();
    let theme_id = s.resolved_theme_id(cx_dark);
    let tokens = theme_tokens(theme_id);
    let kit = tokens.to_kit();

    let mut overlays = Vec::new();
    if let Some(err) = &s.db_error {
        let banner = app_ctx::error_banner("db-open-error", "Gagal membuka database", err)
            .variant(ErrorBannerVariant::Empty)
            .on_retry(|s: &mut AppState| {
                if let Some(handle) = s.app_handle.clone() {
                    app_ctx::open_default_backend_async(handle);
                }
            })
            .build(&tokens, &kit);
        let screen = col()
            .key("db-error-screen")
            .w_full()
            .h_full()
            .center()
            .padding(32.0)
            .fill(tokens.bg_app)
            .child(col().w_full().max_w(520.0).child(banner));
        return rune_kit::root(screen, overlays);
    }

    let page_el = render_active_page(s, cx, &tokens, &kit, &mut overlays);

    let mut content = col()
        .key("main-content")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(32.0)
        .py(28.0)
        .gap(20.0)
        .fill(tokens.bg_app)
        .child(page_el);

    if let Some(preview) = s.widget_preview
        && let Some(extra) = render_widget_preview(preview, &tokens, &kit, &mut overlays)
    {
        content = content.child(extra);
    }

    widgets::toast::view(
        &s.toasts,
        &tokens,
        &kit,
        &mut overlays,
        |s: &mut AppState| &mut s.toasts,
    );

    let shell = row()
        .key("app-shell")
        .w_full()
        .h_full()
        .fill(tokens.bg_app)
        .child(sidebar(s, &tokens))
        .child(content);

    rune_kit::root(shell, overlays)
}

fn poll(s: &mut AppState, now: f64, tx: &mut Tx) -> bool {
    s.toasts.tick(now, tx)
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
            ("riwayat", |s| {
                s.active_page = NavPage::Riwayat;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("layanan", |s| {
                s.active_page = NavPage::Layanan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("stok", |s| {
                s.active_page = NavPage::Stok;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("laporan", |s| {
                s.active_page = NavPage::Laporan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("pengaturan", |s| {
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("pengaturan-memuat", |s| {
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
                s.pengaturan.loading_settings = true;
                s.pengaturan.loading_backups = true;
                s.pengaturan.loading_google = true;
            }),
            ("pengaturan-terisi", |s| {
                use fotocopy_core::backup::BackupFile;
                use fotocopy_core::google::GoogleStatus;
                use fotocopy_core::settings::Settings;

                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
                s.store_name = "Fotocopy Berkah Jaya".to_string();
                s.pengaturan.apply_loaded_settings(&Settings {
                    store_name: "Fotocopy Berkah Jaya".to_string(),
                    store_address: "Jl. Ahmad Yani No. 45, Bandung".to_string(),
                    store_phone: "0812-3456-7890".to_string(),
                });
                s.pengaturan.backups = vec![
                    BackupFile {
                        name: "auto-20261217-080000-000.db".to_string(),
                        size_bytes: 147_456,
                        created_at: "2026-12-17T08:00:00Z".to_string(),
                    },
                    BackupFile {
                        name: "auto-20261216-080000-000.db".to_string(),
                        size_bytes: 143_360,
                        created_at: "2026-12-16T08:00:00Z".to_string(),
                    },
                ];
                s.pengaturan.google_status = Some(GoogleStatus {
                    configured: true,
                    signed_in: true,
                    email: Some("admin@berkahjaya.id".to_string()),
                    auto_backup: true,
                    last_cloud_backup_at: Some("2026-12-17T07:30:00Z".to_string()),
                    last_cloud_error: None,
                });
            }),
            ("pengaturan-galat", |s| {
                use fotocopy_core::google::GoogleStatus;

                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
                s.pengaturan.settings_error = Some(UiError::from("database is locked".to_string()));
                s.pengaturan.backups_error = Some(UiError::from(
                    "Folder cadangan lokal tidak dapat dibaca.".to_string(),
                ));
                s.pengaturan.google_status = Some(GoogleStatus {
                    configured: false,
                    signed_in: false,
                    email: None,
                    auto_backup: false,
                    last_cloud_backup_at: None,
                    last_cloud_error: None,
                });
            }),
            ("widget-toast", |s| {
                s.active_page = NavPage::Kasir;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
                s.toasts.seed(
                    ToastKind::Info,
                    "Menyinkronkan cadangan lokal",
                    Some("Basis data SQLite siap dicadangkan.".to_string()),
                    Some(6.0),
                );
                s.toasts.seed(
                    ToastKind::Success,
                    "Transaksi berhasil disimpan",
                    Some("Nota #TRX-20261217-001 dicetak (Rp 24.500).".to_string()),
                    Some(6.0),
                );
            }),
            ("widget-confirm", |s| {
                s.active_page = NavPage::Riwayat;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
                s.widget_preview = Some(WidgetPreview::ConfirmDialog);
            }),
            ("widget-pager", |s| {
                s.active_page = NavPage::Riwayat;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
                s.widget_preview = Some(WidgetPreview::Pager);
            }),
        ],
        poll: Some(poll),
        on_key: Some(handle_key),
        ..AppSpec::new("Manajemen Fotocopy", (1160.0, 760.0), AppState::default, view)
    }
}

/// Membangun [`App`] dengan backend opsional serta halaman awal opsional.
pub fn build_app(
    backend: Option<Result<Arc<Backend>, UiError>>,
    initial_page: Option<NavPage>,
) -> App<AppState> {
    let app = App::new(app_spec());
    let handle = app.handle();
    let init_handle = handle.clone();
    let has_backend = matches!(&backend, Some(Ok(_)));

    let app = app.init(move || {
        let mut state = match backend {
            Some(Ok(b)) => AppState::with_backend(b, init_handle),
            Some(Err(err)) => AppState {
                app_handle: Some(init_handle),
                db_error: Some(err),
                ..AppState::default()
            },
            None => AppState {
                app_handle: Some(init_handle),
                ..AppState::default()
            },
        };
        if let Some(page) = initial_page {
            state.active_page = page;
        }
        state
    });

    if has_backend {
        let ready_handle = handle.clone();
        app.on_ready(move |_| {
            ready_handle.update(|s, _| {
                if s.backend.is_some() {
                    app_ctx::run_startup(s);
                    on_enter_page(s, s.active_page);
                }
            });
        })
    } else {
        app
    }
}

/// Konstruktor untuk pengujian headless dengan [`Backend`] nyata pada folder sementara `dir`.
pub fn app_with_temp_backend(
    dir: &Path,
    initial_page: NavPage,
) -> Result<(App<AppState>, Arc<Backend>), UiError> {
    let backend = Arc::new(Backend::open(dir)?);
    let app = build_app(Some(Ok(Arc::clone(&backend))), Some(initial_page));
    Ok((app, backend))
}

pub fn run() {
    let is_headless_cli = std::env::args()
        .any(|arg| matches!(arg.as_str(), "--snap" | "--tree" | "--html" | "--video"));
    let backend = if is_headless_cli {
        None
    } else {
        Some(Backend::open_default().map(Arc::new))
    };
    build_app(backend, None).run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{App, Env, Key, KeyEvent, Mods, Runtime};

    #[test]
    fn sidebar_switches_all_pages() {
        let mut rt = Runtime::new(AppState::default(), view, (1160.0, 760.0), Env::default())
            .strict_keys(true);
        rt.frame(0.0);
        assert_eq!(rt.state.active_page, NavPage::Kasir);
        assert!(rt.find("page-kasir").is_some());

        for page in NavPage::ALL {
            let key = format!("nav-{}", page.slug());
            let (x, y) = rt.find(&key).expect("nav button should exist");
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.state.active_page, page);
            let page_key = format!("page-{}", page.slug());
            assert!(
                rt.find(&page_key).is_some(),
                "halaman {page_key} harus ter-render setelah navigasi"
            );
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

    #[test]
    fn app_spec_keyboard_shortcuts_route_to_kasir_hook() {
        let mut rt = App::new(app_spec()).headless_runtime((1160.0, 760.0), Env::default());
        rt.frame(0.0);

        // Pindah ke Riwayat lalu tekan F2 -> kembali ke Kasir
        rt.update(|s, _| s.active_page = NavPage::Riwayat);
        rt.frame(0.016);
        rt.key(KeyEvent {
            key: Key::Function(2),
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.active_page, NavPage::Kasir);

        // Pindah ke Stok lalu tekan '/' -> kembali ke Kasir
        rt.update(|s, _| s.active_page = NavPage::Stok);
        rt.frame(0.016);
        rt.key(KeyEvent {
            key: Key::Text("/".to_string()),
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.active_page, NavPage::Kasir);

        // Tekan Ctrl+Enter di Kasir (hook kosong tidak panik)
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::CMD,
        });
        rt.frame(0.016);
        assert_eq!(rt.state.active_page, NavPage::Kasir);
    }

    #[test]
    fn app_spec_toast_appears_and_auto_dismisses() {
        let mut rt = App::new(app_spec()).headless_runtime((1160.0, 760.0), Env::default());
        rt.frame(0.0);
        assert!(rt.state.toasts.is_empty());

        rt.update(|s, tx| {
            s.toasts
                .info("Sinkronisasi selesai", Some("Semua data mutakhir.".into()), tx);
        });
        rt.frame(0.0);
        assert!(rt.find("toast-1").is_some());

        rt.frame(6.2);
        assert!(rt.state.toasts.is_empty());
        assert!(rt.find("toast-1").is_none());
    }

    #[test]
    fn db_open_failure_renders_fullscreen_error_banner_without_panic() {
        let app = build_app(
            Some(Err(UiError::from("Gagal membuka database: izin ditolak".to_string()))),
            None,
        );
        let mut rt = app.headless_runtime((1160.0, 760.0), Env::default());
        rt.frame(0.0);

        assert!(rt.find("db-error-screen").is_some());
        assert!(rt.find("db-open-error").is_some());
        assert!(rt.find("db-open-error-retry").is_some());
    }
}
