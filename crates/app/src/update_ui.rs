//! Antarmuka dan orkestrasi pembaruan aplikasi (*check for updates* & *in-app self-update*).

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use fotocopy_core::Host;
use fotocopy_core::updater::{
    AvailableUpdate, DownloadProgress, UpdateCheckResult, UpdateConfig, current_platform,
};
use rune::{El, TextStyle, col, el, icon, row, spacer, text};
use rune_kit::{Badge, BadgeVariant, Button, Kit};

use crate::backend::{APP_VERSION, UiError};
use crate::format::{format_bytes, format_date_time};
use crate::host::DesktopHost;
use crate::pages::{body_style, info_row, section_card};
use crate::theme::ThemeTokens;
use crate::widgets::{Modal, primary_button_skin, secondary_button_skin};
use crate::{AppState, app_ctx, icons};

/// State global fitur pembaruan aplikasi yang dibagikan ke Beranda, Top Bar, dan Pengaturan.
#[derive(Debug, Default)]
pub struct UpdateState {
    pub checking: bool,
    pub last_checked_at: Option<String>,
    pub latest_known_version: Option<String>,
    pub available: Option<AvailableUpdate>,
    pub dismissed_version: Option<String>,
    pub check_error: Option<UiError>,
    pub installing: bool,
    pub progress: Option<DownloadProgress>,
    pub install_error: Option<UiError>,
    pub installed_pending_restart: bool,
    pub dialog_open: bool,
    pub config_override: Option<UpdateConfig>,
}

impl UpdateState {
    /// Mengembalikan `true` jika ada pembaruan baru yang belum disembunyikan di banner Beranda.
    pub fn has_banner_notification(&self) -> bool {
        if self.installed_pending_restart {
            return true;
        }
        self.available
            .as_ref()
            .is_some_and(|u| self.dismissed_version.as_deref() != Some(u.version.as_str()))
    }

    fn effective_config(&self) -> UpdateConfig {
        self.config_override.clone().unwrap_or_default()
    }
}

/// Memeriksa pembaruan di thread latar.
///
/// Jika `silent == true` (pemeriksaan otomatis saat startup), kegagalan jaringan diabaikan diam-diam
/// agar tidak mengganggu operasional kasir saat offline.
pub fn check_updates(s: &mut AppState, silent: bool) {
    if s.update.checking || s.update.installing || s.backend.is_none() {
        return;
    }
    s.update.checking = true;
    if !silent {
        s.update.check_error = None;
    }
    let config = s.update.effective_config();

    let started = app_ctx::run_job(
        s,
        "app.update_check",
        move |b| b.update_check(&config),
        move |s, tx, res| {
            s.update.checking = false;
            match res {
                Ok(UpdateCheckResult::Available(avail)) => {
                    let ver = avail.version.clone();
                    s.update.last_checked_at = Some(Utc::now().to_rfc3339());
                    s.update.latest_known_version = Some(ver.clone());
                    s.update.available = Some(avail);
                    s.update.check_error = None;
                    s.toasts.info(
                        format!("Pembaruan v{ver} tersedia"),
                        Some(
                            "Klik notifikasi pembaruan atau buka Pengaturan untuk memasang."
                                .to_string(),
                        ),
                        tx,
                    );
                    true
                }
                Ok(UpdateCheckResult::UpToDate { latest_version, .. }) => {
                    s.update.last_checked_at = Some(Utc::now().to_rfc3339());
                    s.update.latest_known_version = Some(latest_version);
                    s.update.available = None;
                    s.update.check_error = None;
                    if !silent {
                        s.toasts.success(
                            "Aplikasi sudah versi terbaru",
                            Some(format!("Versi terpasang v{APP_VERSION}.")),
                            tx,
                        );
                    }
                    true
                }
                Err(err) => {
                    if silent {
                        false
                    } else {
                        s.update.check_error = Some(err.clone());
                        app_ctx::toast_error(s, tx, "Gagal memeriksa pembaruan", &err);
                        true
                    }
                }
            }
        },
    );

    if !started {
        s.update.checking = false;
    }
}

/// Mengunduh, memverifikasi SHA-256 + Ed25519, mencadangkan DB, lalu memasang pembaruan in-app.
pub fn install_available_update(s: &mut AppState) {
    if s.update.installing || s.update.checking {
        return;
    }
    let Some(avail) = s.update.available.clone() else {
        return;
    };
    let (Some(backend), Some(handle)) = (s.backend.clone(), s.app_handle.clone()) else {
        return;
    };

    s.update.installing = true;
    s.update.install_error = None;
    s.update.progress = Some(DownloadProgress {
        downloaded_bytes: 0,
        total_bytes: avail.asset.size_bytes,
    });
    let config = s.update.effective_config();

    let spawn_res = rune::task::spawn("fotocopy-update-install", move || {
        let progress_handle = handle.clone();
        let mut last_emit = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .unwrap_or_else(Instant::now);

        let result = backend.update_download_and_install(&avail, &config, move |prog| {
            let is_complete = prog
                .total_bytes
                .is_some_and(|total| prog.downloaded_bytes >= total);
            if is_complete || last_emit.elapsed() >= Duration::from_millis(80) {
                last_emit = Instant::now();
                progress_handle.update(move |state, _| {
                    state.update.progress = Some(prog);
                });
            }
        });

        let relaunch_backend = Arc::clone(&backend);
        handle.update_if(move |state, tx| {
            state.update.installing = false;
            match result {
                Ok(()) => {
                    state.update.installed_pending_restart = true;
                    state.update.install_error = None;
                    state.toasts.success(
                        format!("Pembaruan v{} selesai dipasang", avail.version),
                        Some("Memulai ulang aplikasi ke versi terbaru…".to_string()),
                        tx,
                    );
                    if !cfg!(test) {
                        match relaunch_backend.update_relaunch() {
                            Ok(()) => std::process::exit(0),
                            Err(err) => {
                                state.update.install_error = Some(err);
                            }
                        }
                    }
                }
                Err(err) => {
                    state.update.install_error = Some(err.clone());
                    app_ctx::toast_error(state, tx, "Gagal memasang pembaruan", &err);
                }
            }
            true
        });
    });

    if let Err(err) = spawn_res {
        s.update.installing = false;
        s.update.install_error = Some(UiError::from(format!(
            "Gagal memulai proses pembaruan: {err}"
        )));
    }
}

/// Menjalankan ulang aplikasi secara manual bila auto-relaunch tidak langsung menutup proses.
pub fn relaunch_now(s: &mut AppState) {
    let Some(backend) = s.backend.clone() else {
        return;
    };
    match backend.update_relaunch() {
        Ok(()) => {
            if !cfg!(test) {
                std::process::exit(0);
            }
        }
        Err(err) => {
            s.update.install_error = Some(err);
        }
    }
}

/// Membuka halaman GitHub Releases di browser bawaan pengguna.
pub fn open_release_page(s: &mut AppState) {
    let url = s
        .update
        .available
        .as_ref()
        .map(|u| u.release_url.clone())
        .unwrap_or_else(|| fotocopy_core::updater::DEFAULT_RELEASES_PAGE_URL.to_string());
    let _ = DesktopHost.open_url(&url);
}

fn progress_bar_el(progress: DownloadProgress, t: &ThemeTokens) -> El {
    let frac = progress.fraction().unwrap_or(0.0);
    let pct = (frac * 100.0).round() as u32;
    let detail = match progress.total_bytes {
        Some(total) => format!(
            "{pct}% • {} / {}",
            format_bytes(Some(progress.downloaded_bytes as f64)),
            format_bytes(Some(total as f64))
        ),
        None => format!(
            "Mengunduh… {}",
            format_bytes(Some(progress.downloaded_bytes as f64))
        ),
    };

    let filled = if frac > 0.0 { frac.max(0.04) } else { 0.08 };
    let remaining = (1.0 - filled).max(0.0);

    col()
        .key("update-progress-box")
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text("Mengunduh & memverifikasi pembaruan…")
                        .font(body_style(13.0, 600.0))
                        .color(t.text_primary),
                )
                .child(
                    text(detail)
                        .font(body_style(12.0, 500.0))
                        .color(t.text_secondary),
                ),
        )
        .child(
            row()
                .w_full()
                .h(8.0)
                .radius(4.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(el().grow(filled).h(8.0).radius(4.0).fill(t.accent_solid))
                .child(el().grow(remaining).h(8.0)),
        )
}

/// Banner notifikasi halus di layar Beranda saat pembaruan tersedia.
pub fn home_update_banner(s: &AppState, t: &ThemeTokens) -> Option<El> {
    if !s.update.has_banner_notification() {
        return None;
    }

    let (label, version_for_dismiss) = if s.update.installed_pending_restart {
        (
            "Pembaruan selesai dipasang, mulai ulang untuk memakai versi baru".to_string(),
            None,
        )
    } else if let Some(avail) = &s.update.available {
        (
            format!("Pembaruan v{} tersedia • Klik untuk melihat & memperbarui", avail.version),
            Some(avail.version.clone()),
        )
    } else {
        return None;
    };

    let mut banner = row()
        .key("home-update-banner")
        .items_center()
        .gap(10.0)
        .px(14.0)
        .py(8.0)
        .radius(999.0)
        .fill(t.accent_soft)
        .border(1.0, t.accent_border)
        .child(
            row()
                .key("home-update-open")
                .role("button")
                .label(&label)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus_ring)
                .focus_ring_radius(8.0)
                .min_h(30.0)
                .items_center()
                .gap(8.0)
                .on_press(|s: &mut AppState| {
                    s.update.dialog_open = true;
                })
                .child(icon(&icons::DOWNLOAD, 15.0).color(t.accent))
                .child(
                    text(label)
                        .font(TextStyle::new(13.0, 600.0))
                        .color(t.accent),
                ),
        );

    if let Some(ver) = version_for_dismiss {
        banner = banner.child(
            el().key("home-update-dismiss")
                .role("button")
                .label("Sembunyikan notifikasi pembaruan")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus_ring)
                .focus_ring_radius(999.0)
                .size(30.0, 30.0)
                .radius(999.0)
                .center()
                .hover_fill(t.accent_border)
                .on_press(move |s: &mut AppState| {
                    s.update.dismissed_version = Some(ver.clone());
                })
                .child(icon(&icons::CLOSE, 12.0).color(t.accent)),
        );
    }

    Some(banner)
}

/// Tombol pil notifikasi ringkas di Top Bar saat pembaruan tersedia.
pub fn topbar_update_pill(s: &AppState, t: &ThemeTokens) -> Option<El> {
    let label = if s.update.installed_pending_restart {
        "Mulai ulang".to_string()
    } else if let Some(avail) = &s.update.available {
        format!("Update v{}", avail.version)
    } else {
        return None;
    };

    Some(
        row()
            .key("topbar-update-btn")
            .role("button")
            .label(&label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus_ring)
            .focus_ring_radius(8.0)
            .min_h(32.0)
            .px(14.0)
            .gap(6.0)
            .items_center()
            .radius(999.0)
            .fill(t.accent_soft)
            .hover_fill(t.accent_border)
            .border(1.0, t.accent_border)
            .on_press(|s: &mut AppState| {
                s.update.dialog_open = true;
            })
            .child(icon(&icons::DOWNLOAD, 14.0).color(t.accent))
            .child(
                text(label)
                    .font(TextStyle::new(12.0, 600.0))
                    .color(t.accent),
            ),
    )
}

/// Kartu "Pembaruan aplikasi" di halaman Pengaturan.
pub fn pengaturan_update_card(s: &AppState, t: &ThemeTokens, k: &Kit) -> El {
    let u = &s.update;
    let status_badge = if u.installed_pending_restart {
        Badge::new("Siap dimulai ulang").variant(BadgeVariant::Success)
    } else if u.installing {
        Badge::new("Memasang…").variant(BadgeVariant::Neutral)
    } else if u.checking {
        Badge::new("Memeriksa…").variant(BadgeVariant::Neutral)
    } else if let Some(avail) = &u.available {
        Badge::new(format!("v{} tersedia", avail.version)).variant(BadgeVariant::Success)
    } else {
        Badge::new(format!("v{APP_VERSION}")).variant(BadgeVariant::Neutral)
    };

    let check_btn = Button::new(if u.checking {
        "Memeriksa…"
    } else {
        "Periksa pembaruan"
    })
    .skin(secondary_button_skin(t, k))
    .icon(&icons::REFRESH)
    .disabled(u.checking || u.installing || s.backend.is_none())
    .on_press(|s: &mut AppState| check_updates(s, false))
    .build(k)
    .key("pengaturan-update-check-btn");

    let mut card = section_card(t, k)
        .key("pengaturan-update-card")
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
                                    text("Pembaruan aplikasi")
                                        .font(body_style(16.0, 700.0))
                                        .color(t.text_primary),
                                )
                                .child(status_badge.build(k)),
                        )
                        .child(
                            text("Periksa rilis terbaru dari GitHub Releases dan pasang pembaruan langsung dengan verifikasi SHA-256 & tanda tangan Ed25519.")
                                .font(body_style(13.0, 400.0))
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                )
                .child(check_btn),
        )
        .child(info_row("Versi terpasang", &format!("v{APP_VERSION}"), t))
        .child(info_row(
            "Platform target",
            current_platform().unwrap_or("Tidak didukung"),
            t,
        ));

    if let Some(checked_at) = &u.last_checked_at {
        card = card.child(info_row(
            "Pemeriksaan terakhir",
            &format_date_time(checked_at),
            t,
        ));
    }

    if let Some(err) = &u.check_error {
        card = card.child(
            app_ctx::error_banner("pengaturan-update-error", "Gagal memeriksa pembaruan", err)
                .on_retry(|s: &mut AppState| check_updates(s, false))
                .build(t, k),
        );
    }

    if let Some(err) = &u.install_error {
        card = card.child(
            app_ctx::error_banner(
                "pengaturan-update-install-error",
                "Gagal memasang pembaruan",
                err,
            )
            .build(t, k),
        );
    }

    if u.installing
        && let Some(prog) = u.progress
    {
        card = card.child(progress_bar_el(prog, t));
    }

    if u.installed_pending_restart {
        let restart_btn = Button::new("Mulai ulang sekarang")
            .skin(primary_button_skin(t, k))
            .icon(&icons::REFRESH)
            .on_press(|s: &mut AppState| relaunch_now(s))
            .build(k)
            .key("pengaturan-update-restart-btn");
        card = card.child(row().w_full().justify_end().child(restart_btn));
    } else if let Some(avail) = &u.available {
        let notes = if avail.notes.trim().is_empty() {
            "Tidak ada catatan rilis tambahan."
        } else {
            avail.notes.trim()
        };
        let action_row = if avail.signature_configured {
            let open_detail_btn = Button::new("Lihat catatan rilis")
                .skin(secondary_button_skin(t, k))
                .disabled(u.installing)
                .on_press(|s: &mut AppState| s.update.dialog_open = true)
                .build(k)
                .key("pengaturan-update-detail-btn");
            let install_btn = Button::new(if u.installing {
                "Memasang…"
            } else {
                "Unduh & Perbarui"
            })
            .skin(primary_button_skin(t, k))
            .icon(&icons::DOWNLOAD)
            .disabled(u.installing)
            .on_press(|s: &mut AppState| {
                s.update.dialog_open = true;
                install_available_update(s);
            })
            .build(k)
            .key("pengaturan-update-install-btn");
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(open_detail_btn)
                .child(install_btn)
        } else {
            let open_web_btn = Button::new("Buka GitHub Releases")
                .skin(secondary_button_skin(t, k))
                .on_press(|s: &mut AppState| open_release_page(s))
                .build(k)
                .key("pengaturan-update-open-web-btn");
            row().w_full().justify_end().child(open_web_btn)
        };

        card = card.child(
            col()
                .key("pengaturan-update-available-box")
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .radius(6.0)
                .fill(t.bg_subtle)
                .border(1.0, t.accent_border)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text(format!("Versi baru tersedia: v{}", avail.version))
                                .font(body_style(14.0, 700.0))
                                .color(t.text_primary),
                        )
                        .child(
                            text(
                                avail
                                    .asset
                                    .size_bytes
                                    .map(|b| format_bytes(Some(b as f64)))
                                    .unwrap_or_default(),
                            )
                            .font(body_style(13.0, 500.0))
                            .color(t.text_muted),
                        ),
                )
                .child(
                    text(notes)
                        .font(body_style(13.0, 400.0))
                        .color(t.text_secondary)
                        .wrap(),
                )
                .child(action_row),
        );
    }

    card
}

/// Modal detail & pemasangan pembaruan yang dapat dibuka dari Beranda, Top Bar, atau Pengaturan.
pub fn render_update_modal(
    s: &AppState,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) {
    let u = &s.update;
    if !u.dialog_open {
        return;
    }

    let (title, description) = if u.installed_pending_restart {
        (
            "Pembaruan Siap Dijalankan".to_string(),
            "Biner aplikasi versi terbaru telah terpasang dan database telah dicadangkan."
                .to_string(),
        )
    } else if let Some(avail) = &u.available {
        (
            format!("Pembaruan v{} Tersedia", avail.version),
            format!(
                "Versi saat ini v{} → v{} ({})",
                avail.current_version, avail.version, avail.platform
            ),
        )
    } else {
        (
            "Pembaruan aplikasi".to_string(),
            format!("Versi terpasang v{APP_VERSION}."),
        )
    };

    let mut body = col().w_full().gap(12.0);

    if let Some(avail) = &u.available {
        let notes = if avail.notes.trim().is_empty() {
            "Tidak ada catatan perubahan pada rilis ini."
        } else {
            avail.notes.trim()
        };
        body = body.child(
            col()
                .w_full()
                .padding(12.0)
                .gap(6.0)
                .radius(6.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(
                    text("Catatan rilis")
                        .font(body_style(13.0, 600.0))
                        .color(t.text_muted),
                )
                .child(
                    text(notes)
                        .font(body_style(13.0, 400.0))
                        .color(t.text_primary)
                        .wrap(),
                ),
        );

        let security_note = if avail.signature_configured {
            "Berkas akan diverifikasi dengan SHA-256 & tanda tangan Ed25519, serta database lokal dicadangkan otomatis sebelum aplikasi dimulai ulang."
        } else {
            "Build pengembangan ini belum menanam kunci publik Ed25519. Untuk keamanan, pasang pembaruan resmi melalui GitHub Releases."
        };
        body = body.child(
            text(security_note)
                .font(body_style(13.0, 400.0))
                .color(t.text_muted)
                .wrap(),
        );
    }

    if u.installing
        && let Some(prog) = u.progress
    {
        body = body.child(progress_bar_el(prog, t));
    }

    if let Some(err) = &u.install_error {
        body = body.child(
            app_ctx::error_banner("update-modal-error", "Gagal memasang pembaruan", err)
                .build(t, k),
        );
    }

    let close_btn = Button::new(if u.installing { "Sedang mengunduh…" } else { "Nanti" })
        .skin(secondary_button_skin(t, k))
        .disabled(u.installing)
        .on_press(|s: &mut AppState| {
            if !s.update.installing {
                s.update.dialog_open = false;
            }
        })
        .build(k)
        .key("update-modal-close");

    let mut footer = row().w_full().items_center().gap(8.0).child(spacer()).child(close_btn);

    if u.installed_pending_restart {
        let restart_btn = Button::new("Mulai ulang sekarang")
            .skin(primary_button_skin(t, k))
            .icon(&icons::REFRESH)
            .on_press(|s: &mut AppState| relaunch_now(s))
            .build(k)
            .key("update-modal-restart");
        footer = footer.child(restart_btn);
    } else if let Some(avail) = &u.available {
        if avail.signature_configured {
            let install_btn = Button::new(if u.installing {
                "Memasang…"
            } else {
                "Unduh & Perbarui"
            })
            .skin(primary_button_skin(t, k))
            .icon(&icons::DOWNLOAD)
            .disabled(u.installing)
            .on_press(|s: &mut AppState| install_available_update(s))
            .build(k)
            .key("update-modal-install");
            footer = footer.child(install_btn);
        } else {
            let open_btn = Button::new("Buka GitHub Releases")
                .skin(primary_button_skin(t, k))
                .on_press(|s: &mut AppState| open_release_page(s))
                .build(k)
                .key("update-modal-open-web");
            footer = footer.child(open_btn);
        }
    }

    Modal::new("update-modal", title)
        .description(description)
        .open(true)
        .width(520.0)
        .close_disabled(u.installing)
        .close_on_backdrop(!u.installing)
        .child(body)
        .footer(footer)
        .on_close(|s: &mut AppState| {
            if !s.update.installing {
                s.update.dialog_open = false;
            }
        })
        .build(k, overlays);
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    use fotocopy_core::updater::{UpdateConfig, generate_keypair, sign_payload};
    use rune::{Env, Runtime};

    use crate::pages::NavPage;
    use crate::{AppState, Screen, app_with_temp_backend};

    fn wait_until(rt: &mut Runtime<AppState>, mut cond: impl FnMut(&AppState) -> bool) {
        for _ in 0..300 {
            rt.frame(0.016);
            if cond(&rt.state) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("timeout menunggu kondisi state update_ui");
    }

    fn click_key(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("elemen '{key}' harus ada"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    #[test]
    fn headless_cek_pembaruan_memunculkan_banner_dan_modal() {
        let dir = tempfile::tempdir().unwrap();
        let (pub_key, priv_key) = generate_keypair();
        let sha = "a".repeat(64);
        let platform = fotocopy_core::updater::current_platform().unwrap_or("linux-x86_64");
        let sig = sign_payload(&priv_key, "9.9.9", platform, &sha).unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let manifest_json = format!(
            r#"{{
  "version": "9.9.9",
  "released_at": "2026-12-22T07:30:00Z",
  "notes": "- Fitur check for updates\n- Perbaikan stabilitas",
  "release_url": "https://github.com/dzkrii/manajemen-fotocopy-desktop/releases/tag/v9.9.9",
  "platforms": {{
    "{platform}": {{
      "url": "http://{addr}/bin",
      "sha256": "{sha}",
      "signature": "{sig}",
      "size_bytes": 12345678
    }}
  }}
}}"#
        );

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut req = String::new();
            reader.read_line(&mut req).unwrap();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
            }
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                manifest_json.len(),
                manifest_json
            );
            stream.write_all(resp.as_bytes()).unwrap();
        });

        let (app, _) = app_with_temp_backend(dir.path(), NavPage::Pengaturan).unwrap();
        let mut rt = app.headless_runtime((1160.0, 1800.0), Env::default());
        rt.frame(0.0);

        rt.update(move |s, _| {
            s.update.config_override = Some(UpdateConfig {
                manifest_url: format!("http://{addr}/latest.json"),
                public_key_b64: Some(pub_key),
                platform_override: Some(platform.to_string()),
                allow_insecure_local: true,
            });
        });
        rt.frame(0.016);

        click_key(&mut rt, "pengaturan-update-check-btn");
        wait_until(&mut rt, |s| !s.update.checking && s.update.available.is_some());
        server.join().unwrap();

        assert!(rt.find("pengaturan-update-available-box").is_some());
        assert!(rt.find("topbar-update-btn").is_some());
        assert!(!rt.state.toasts.is_empty());

        // Kembali ke Beranda dan pastikan banner notifikasi tampil.
        rt.update(|s, _| s.screen = Screen::Home);
        rt.frame(0.016);
        assert!(rt.find("home-update-banner").is_some());

        // Klik banner -> modal pembaruan terbuka dengan tombol Unduh & Perbarui.
        click_key(&mut rt, "home-update-open");
        assert!(rt.state.update.dialog_open);
        assert!(rt.find("update-modal-install").is_some());
    }
}
