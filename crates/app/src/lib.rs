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
pub mod update_ui;
pub mod widgets;

use std::path::Path;
use std::sync::Arc;

use rune::{App, AppHandle, AppSpec, Cx, El, ScrollSpec, TextStyle, Tx, col, el, text};

use crate::app_ctx::JobTracker;
use crate::backend::{Backend, UiError};
use crate::pages::home;
use crate::pages::kasir::KasirState;
use crate::pages::laporan::LaporanState;
use crate::pages::layanan::LayananState;
use crate::pages::pengaturan::PengaturanState;
use crate::pages::riwayat::RiwayatState;
use crate::pages::stok::StokState;
use crate::pages::{NavPage, handle_key, on_enter_page, render_active_page};
use crate::theme::{ThemeId, ThemePreference, ThemeTokens, theme_tokens};
use crate::update_ui::UpdateState;
use crate::widgets::{
    ConfirmDialog, EmptyState, ErrorBanner, ErrorBannerVariant, Pager, ToastKind, ToastQueue,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WidgetPreview {
    ConfirmDialog,
    Pager,
}

/// Layar utama aplikasi: beranda peluncur ikon atau halaman modul aktif.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Home,
    Page,
}

/// State global aplikasi; setiap halaman menyimpan sub-statenya di modul halamannya masing-masing.
pub struct AppState {
    pub screen: Screen,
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
    pub update: UpdateState,
    widget_preview: Option<WidgetPreview>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            screen: Screen::Home,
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
            update: UpdateState::default(),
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

pub(crate) fn kbd_chip(label: &str, t: &ThemeTokens) -> El {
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

    let shell = match s.screen {
        Screen::Home => col()
            .key("app-shell")
            .w_full()
            .h_full()
            .fill(tokens.bg_app)
            .child(home::view(s, cx, &tokens)),
        Screen::Page => {
            let win_w = cx.window_width();
            let (pad_x, pad_y) = if win_w < 720.0 {
                (16.0, 20.0)
            } else {
                (32.0, 28.0)
            };

            let page_el = render_active_page(s, cx, &tokens, &kit, &mut overlays);

            let mut content = col()
                .key("main-content")
                .w_full()
                .items_center()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .px(pad_x)
                .py(pad_y)
                .gap(20.0)
                .fill(tokens.bg_app)
                .child(page_el);

            if let Some(preview) = s.widget_preview
                && let Some(extra) = render_widget_preview(preview, &tokens, &kit, &mut overlays)
            {
                content = content.child(extra);
            }

            col()
                .key("app-shell")
                .w_full()
                .h_full()
                .fill(tokens.bg_app)
                .child(home::topbar(s, win_w, &tokens))
                .child(content)
        }
    };

    update_ui::render_update_modal(s, &tokens, &kit, &mut overlays);

    widgets::toast::view(
        &s.toasts,
        &tokens,
        &kit,
        &mut overlays,
        |s: &mut AppState| &mut s.toasts,
    );

    rune_kit::root(shell, overlays)
}

fn poll(s: &mut AppState, now: f64, tx: &mut Tx) -> bool {
    s.toasts.tick(now, tx)
}

pub fn app_spec() -> AppSpec<AppState> {
    AppSpec {
        scenes: &[
            ("home", |s| {
                s.screen = Screen::Home;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("terang", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("krem", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Krem);
            }),
            ("gelap", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Gelap);
            }),
            ("malam", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Malam);
            }),
            ("kasir", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Kasir;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("riwayat", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Riwayat;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("layanan", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Layanan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("stok", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Stok;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("laporan", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Laporan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("pengaturan", |s| {
                s.screen = Screen::Page;
                s.active_page = NavPage::Pengaturan;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            }),
            ("pengaturan-memuat", |s| {
                s.screen = Screen::Page;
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

                s.screen = Screen::Page;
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

                s.screen = Screen::Page;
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
                s.screen = Screen::Page;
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
                s.screen = Screen::Page;
                s.active_page = NavPage::Riwayat;
                s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
                s.widget_preview = Some(WidgetPreview::ConfirmDialog);
            }),
            ("widget-pager", |s| {
                s.screen = Screen::Page;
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
            state.screen = Screen::Page;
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
                    if s.screen == Screen::Page {
                        on_enter_page(s, s.active_page);
                    }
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
    use std::time::{Duration, Instant};

    use super::*;
    use rune::{App, Env, Key, KeyEvent, Mods, Runtime};

    fn click_key(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("elemen '{key}' tidak ditemukan"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    fn focused_key(rt: &Runtime<AppState>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|e| e.focused)
            .and_then(|e| e.key)
    }

    fn wait_until(rt: &mut Runtime<AppState>, mut cond: impl FnMut(&AppState) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !cond(&rt.state) {
            assert!(
                Instant::now() < deadline,
                "batas waktu tunggu pekerjaan latar terlampaui"
            );
            rt.frame(0.016);
            std::thread::sleep(Duration::from_millis(10));
        }
        rt.frame(0.016);
    }

    #[test]
    fn beranda_default_dan_navigasi_ubin_serta_topbar() {
        let mut rt = App::new(app_spec())
            .headless_runtime((1160.0, 760.0), Env::default());
        rt.frame(0.0);

        // (a) Mulai di beranda tanpa sidebar dan tanpa teks "Kerangka UI Rune".
        assert_eq!(rt.state.screen, Screen::Home);
        assert!(rt.find("home-screen").is_some());
        assert!(rt.find("sidebar").is_none());
        assert!(rt.find("app-topbar").is_none());
        let tree = rt.accessibility_json().to_string();
        assert!(!tree.contains("Kerangka UI Rune"));
        assert!(tree.contains(&rt.state.store_name));

        // (b) Klik tiap ubin beranda membuka halaman yang benar, lalu (c) tombol topbar-home kembali ke beranda.
        for page in NavPage::ALL {
            let tile_key = format!("home-{}", page.slug());
            click_key(&mut rt, &tile_key);
            assert_eq!(rt.state.screen, Screen::Page);
            assert_eq!(rt.state.active_page, page);
            assert!(rt.find("app-topbar").is_some());
            assert!(rt.find("sidebar").is_none());

            let page_key = format!("page-{}", page.slug());
            assert!(
                rt.find(&page_key).is_some(),
                "halaman {page_key} harus ter-render setelah navigasi"
            );

            click_key(&mut rt, "topbar-home");
            assert_eq!(rt.state.screen, Screen::Home);
            assert!(rt.find("home-screen").is_some());
        }

        // Switcher di top bar memindahkan antar halaman langsung.
        click_key(&mut rt, "home-kasir");
        assert_eq!(rt.state.active_page, NavPage::Kasir);
        click_key(&mut rt, "nav-laporan");
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Laporan);
        assert!(rt.find("page-laporan").is_some());
    }

    #[test]
    fn beranda_tidak_memicu_job_dan_ubin_memanggil_on_enter_page() {
        let dir = tempfile::tempdir().unwrap();
        let backend = Arc::new(Backend::open(dir.path()).unwrap());
        backend
            .service_save(fotocopy_core::services::ServiceInput {
                id: None,
                name: "Fotocopy A4".into(),
                category: "fotocopy".into(),
                unit: "lembar".into(),
                price: 300,
                active: true,
                tiers: vec![],
                stock_usage: vec![],
            })
            .unwrap();
        backend
            .stock_save(fotocopy_core::stock::StockItemInput {
                id: None,
                name: "Kertas A4".into(),
                unit: "rim".into(),
                qty: 10.0,
                min_qty: 2.0,
            })
            .unwrap();

        let app = build_app(Some(Ok(Arc::clone(&backend))), None);
        let mut rt = app.headless_runtime_with_on_ready((1160.0, 760.0), Env::default());
        rt.frame(0.0);

        // Start di beranda: tidak memuat data halaman Kasir maupun Stok.
        assert_eq!(rt.state.screen, Screen::Home);
        assert!(!rt.state.kasir.services_loaded);
        assert!(rt.state.stok.items.is_empty());

        // Klik ubin Stok -> on_enter_page terpanggil dan data stok dimuat.
        click_key(&mut rt, "home-stok");
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Stok);
        wait_until(&mut rt, |s| !s.stok.items.is_empty());
        assert_eq!(rt.state.stok.items[0].name, "Kertas A4");

        // Kembali ke beranda lewat topbar-home -> katalog kasir tetap belum dimuat.
        click_key(&mut rt, "topbar-home");
        assert_eq!(rt.state.screen, Screen::Home);
        assert!(!rt.state.kasir.services_loaded);

        // Klik ubin Kasir -> on_enter_page terpanggil dan katalog kasir dimuat.
        click_key(&mut rt, "home-kasir");
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Kasir);
        wait_until(&mut rt, |s| s.kasir.services_loaded);
        assert_eq!(rt.state.kasir.services.len(), 1);
    }

    #[test]
    fn esc_kembali_ke_beranda_kecuali_saat_modal_stok_terbuka() {
        let mut rt = App::new(app_spec()).headless_runtime((1160.0, 760.0), Env::default());
        rt.frame(0.0);

        // Masuk ke Stok lalu tekan Esc -> kembali ke beranda.
        click_key(&mut rt, "home-stok");
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Stok);
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Home);

        // Masuk lagi ke Stok, buka modal tambah barang -> Esc hanya menutup modal.
        click_key(&mut rt, "home-stok");
        click_key(&mut rt, "stok-add-btn");
        assert!(rt.state.stok.item_modal_open);
        assert!(rt.find("stok-item-modal-dialog").is_some());

        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert!(!rt.state.stok.item_modal_open);
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Stok);

        // Fokus pada kolom cari Stok -> tekan Esc hanya melepas fokus teks, belum keluar ke beranda.
        click_key(&mut rt, "stok-search");
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Stok);

        // Esc berikutnya (tidak sedang mengetik dan modal tertutup) kembali ke beranda.
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Home);
    }

    #[test]
    fn pintasan_beranda_angka_panah_dan_slash_ke_kasir() {
        let mut rt = App::new(app_spec()).headless_runtime((1160.0, 760.0), Env::default());
        rt.frame(0.0);
        assert_eq!(rt.state.screen, Screen::Home);

        // `/` dari beranda pindah ke Kasir dan memfokuskan pencarian.
        rt.key(KeyEvent {
            key: Key::Text("/".to_string()),
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Kasir);
        // Verifikasi fokus benar-benar di input pencarian Kasir dengan mengetik.
        rt.key(KeyEvent {
            key: Key::Text("a4".to_string()),
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.kasir.search_edit.text, "a4");
        // Pastikan Esc di pencarian Kasir membersihkan teks dulu, bukan langsung keluar ke beranda.
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Page);
        assert!(rt.state.kasir.search_edit.text.is_empty());

        // Alt+Home kembali ke beranda.
        rt.key(KeyEvent {
            key: Key::Home,
            mods: Mods::ALT,
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Home);

        // Angka 1..6 di beranda membuka masing-masing halaman ke-n.
        for (idx, expected) in NavPage::ALL.into_iter().enumerate() {
            let num = (idx + 1).to_string();
            rt.key(KeyEvent {
                key: Key::Text(num),
                mods: Mods::default(),
            });
            rt.frame(0.016);
            assert_eq!(rt.state.screen, Screen::Page);
            assert_eq!(rt.state.active_page, expected);

            click_key(&mut rt, "topbar-home");
            assert_eq!(rt.state.screen, Screen::Home);
        }

        // Navigasi keyboard pada ubin beranda (Panah + Enter).
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(focused_key(&rt).as_deref(), Some("home-kasir"));

        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(focused_key(&rt).as_deref(), Some("home-riwayat"));

        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Riwayat);

        // Alt+1..6 dari halaman langsung berpindah ke halaman tujuan.
        rt.key(KeyEvent {
            key: Key::Text("4".to_string()),
            mods: Mods::ALT,
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Stok);
    }

    #[test]
    fn render_beranda_dan_halaman_di_lebar_640_900_1280_tanpa_panik() {
        for (w, h) in [(640.0, 600.0), (900.0, 640.0), (1280.0, 760.0)] {
            let mut rt = Runtime::new(AppState::default(), view, (w, h), Env::default())
                .strict_keys(true);
            rt.frame(0.0);
            assert!(rt.find("home-screen").is_some(), "beranda harus tampil pada {w}x{h}");
            for page in NavPage::ALL {
                let key = format!("home-{}", page.slug());
                assert!(rt.find(&key).is_some(), "ubin {key} harus tampil pada {w}x{h}");
            }

            // Uji render setiap halaman + top bar pada lebar yang sama.
            for page in NavPage::ALL {
                rt.update(|s, _| {
                    s.screen = Screen::Page;
                    s.active_page = page;
                });
                rt.frame(0.016);
                assert!(rt.find("app-topbar").is_some());
                assert!(rt.find("topbar-home").is_some());
                assert!(rt.find(&format!("page-{}", page.slug())).is_some());
            }
        }
    }

    #[test]
    fn settings_theme_selector_switches_themes() {
        let state = AppState {
            screen: Screen::Page,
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
        rt.update(|s, _| {
            s.screen = Screen::Page;
            s.active_page = NavPage::Riwayat;
        });
        rt.frame(0.016);
        rt.key(KeyEvent {
            key: Key::Function(2),
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Page);
        assert_eq!(rt.state.active_page, NavPage::Kasir);

        // Pindah ke Stok lalu tekan '/' -> kembali ke Kasir
        rt.update(|s, _| {
            s.screen = Screen::Page;
            s.active_page = NavPage::Stok;
        });
        rt.frame(0.016);
        rt.key(KeyEvent {
            key: Key::Text("/".to_string()),
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.screen, Screen::Page);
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

        // Toast bekerja baik di layar beranda.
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

    #[test]
    #[ignore = "jalankan manual untuk menghasilkan tangkapan layar beranda dan top bar"]
    fn render_shell_beranda_screenshots() {
        let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/rune-spike/shell-beranda");
        std::fs::create_dir_all(&out_dir).unwrap();

        let render_snap = |filename: &str, size: (u32, u32), setup: fn(&mut AppState)| {
            let mut state = AppState {
                store_name: "Fotocopy Berkah Jaya".to_string(),
                ..Default::default()
            };
            setup(&mut state);
            let path = out_dir.join(filename);
            App::new(app_spec())
                .with_state(state)
                .args([
                    "--snap".to_string(),
                    path.to_string_lossy().into_owned(),
                    "--size".to_string(),
                    format!("{}x{}", size.0, size.1),
                ])
                .run();
        };

        render_snap("beranda-terang-1280.png", (1280, 760), |s| {
            s.screen = Screen::Home;
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
        });
        render_snap("beranda-gelap-1280.png", (1280, 760), |s| {
            s.screen = Screen::Home;
            s.theme_pref = ThemePreference::Theme(ThemeId::Gelap);
        });
        render_snap("beranda-terang-700.png", (700, 620), |s| {
            s.screen = Screen::Home;
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
        });
        render_snap("beranda-gelap-700.png", (700, 620), |s| {
            s.screen = Screen::Home;
            s.theme_pref = ThemePreference::Theme(ThemeId::Gelap);
        });
        render_snap("kasir-topbar-terang-1280.png", (1280, 760), |s| {
            s.screen = Screen::Page;
            s.active_page = NavPage::Kasir;
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
        });
        render_snap("kasir-topbar-terang-700.png", (700, 760), |s| {
            s.screen = Screen::Page;
            s.active_page = NavPage::Kasir;
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
        });
        render_snap("stok-topbar-terang-1280.png", (1280, 760), |s| {
            s.screen = Screen::Page;
            s.active_page = NavPage::Stok;
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
        });
    }
}
