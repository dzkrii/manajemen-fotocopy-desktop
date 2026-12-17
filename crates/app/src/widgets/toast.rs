//! Antrean notifikasi toast global dengan dukungan auto-dismiss dan pause saat hover/focus
//! (porting `ToastHost.svelte` + `stores/toast.svelte.ts`).

use rune::{El, Tx, icon};
use rune_kit::{Kit, Toast, ToastEffect, ToastEntry, ToastEvent, ToastRegion, ToastStack, glyphs};

use crate::icons;
use crate::theme::ThemeTokens;

/// Durasi default auto-dismiss toast sukses/info dalam detik (sama dengan 6000 ms di Svelte).
pub const DEFAULT_TOAST_DURATION_SECS: f64 = 6.0;

/// Jenis notifikasi toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Info,
}

/// Isi satu pesan toast dalam antrean.
#[derive(Clone, Debug, PartialEq)]
pub struct ToastMessage {
    pub kind: ToastKind,
    pub title: String,
    pub detail: Option<String>,
    pub duration_secs: Option<f64>,
}

/// Antrean toast global berbasis `rune_kit::ToastStack`.
#[derive(Clone, Debug, Default)]
pub struct ToastQueue {
    stack: ToastStack<ToastMessage>,
    clock: f64,
    next_seq: u64,
    needs_wake_sync: bool,
}

impl ToastQueue {
    /// Membuat antrean toast kosong.
    pub fn new() -> Self {
        Self::default()
    }

    /// Waktu virtual/aplikasi terakhir yang diketahui antrean toast.
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// Mengembalikan seluruh entri toast aktif (paling lama di depan, paling baru di akhir).
    pub fn entries(&self) -> &[ToastEntry<ToastMessage>] {
        self.stack.entries()
    }

    /// Mengembalikan `true` bila tidak ada toast yang sedang tampil.
    pub fn is_empty(&self) -> bool {
        self.stack.entries().is_empty()
    }

    /// Menambahkan toast sukses (hilang otomatis setelah 6 detik).
    pub fn success(
        &mut self,
        title: impl Into<String>,
        detail: Option<String>,
        tx: &mut Tx,
    ) -> u64 {
        self.push(
            ToastKind::Success,
            title,
            detail,
            Some(DEFAULT_TOAST_DURATION_SECS),
            tx,
        )
    }

    /// Menambahkan toast error (tetap tampil sampai ditutup manual oleh pengguna).
    pub fn error(
        &mut self,
        title: impl Into<String>,
        detail: Option<String>,
        tx: &mut Tx,
    ) -> u64 {
        self.push(ToastKind::Error, title, detail, None, tx)
    }

    /// Menambahkan toast informasi (hilang otomatis setelah 6 detik).
    pub fn info(&mut self, title: impl Into<String>, detail: Option<String>, tx: &mut Tx) -> u64 {
        self.push(
            ToastKind::Info,
            title,
            detail,
            Some(DEFAULT_TOAST_DURATION_SECS),
            tx,
        )
    }

    /// Menambahkan toast ke antrean dengan durasi kustom (`None` = persisten) dan menjadwalkan wake.
    pub fn push(
        &mut self,
        kind: ToastKind,
        title: impl Into<String>,
        detail: Option<String>,
        duration_secs: Option<f64>,
        tx: &mut Tx,
    ) -> u64 {
        let now = tx.clock();
        self.clock = now;
        let id = self.push_at(kind, title, detail, duration_secs, now);
        self.sync_wake(tx);
        id
    }

    /// Menambahkan toast tanpa [`Tx`] (untuk inisialisasi scene atau pengujian deterministik).
    pub fn seed(
        &mut self,
        kind: ToastKind,
        title: impl Into<String>,
        detail: Option<String>,
        duration_secs: Option<f64>,
    ) -> u64 {
        self.needs_wake_sync = duration_secs.is_some();
        self.push_at(kind, title, detail, duration_secs, self.clock)
    }

    fn push_at(
        &mut self,
        kind: ToastKind,
        title: impl Into<String>,
        detail: Option<String>,
        duration_secs: Option<f64>,
        now: f64,
    ) -> u64 {
        self.next_seq = self.next_seq.wrapping_add(1);
        let key = format!("toast-{}", self.next_seq);
        let msg = ToastMessage {
            kind,
            title: title.into(),
            detail,
            duration_secs,
        };
        let _ = self.stack.step(ToastEvent::Shown {
            key,
            options: msg,
            secs: duration_secs,
            now,
        });
        self.stack.front().map_or(0, |e| e.id)
    }

    /// Menutup satu toast berdasarkan `id`.
    pub fn dismiss(&mut self, id: u64) {
        let _ = self.stack.step(ToastEvent::Dismissed {
            id: Some(id),
            now: self.clock,
        });
    }

    /// Menutup seluruh toast di antrean.
    pub fn clear(&mut self) {
        let _ = self.stack.step(ToastEvent::Dismissed {
            id: None,
            now: self.clock,
        });
    }

    /// Menjeda atau melanjutkan hitung mundur saat pointer masuk/keluar area toast.
    pub fn set_pointer_hover(&mut self, over: bool, tx: &mut Tx) {
        let now = tx.clock();
        self.clock = now;
        let ev = if over {
            ToastEvent::PointerOver { now }
        } else {
            ToastEvent::PointerLeft { now }
        };
        let effects = self.stack.step(ev);
        self.apply_effects(effects, tx);
    }

    /// Memproses tick waktu di `AppSpec::poll`; mengembalikan `true` hanya jika ada toast yang tertutup.
    pub fn tick(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.clock = now;
        if self.needs_wake_sync {
            self.needs_wake_sync = false;
            self.sync_wake(tx);
        }
        let Some(next_due) = self.stack.next_due() else {
            return false;
        };
        if now + 1e-3 < next_due {
            return false;
        }
        let effects = self.stack.step(ToastEvent::Tick { now });
        let mut closed_any = false;
        for eff in effects {
            match eff {
                ToastEffect::Closed(_) => closed_any = true,
                ToastEffect::WakeAt(due) => tx.wake_at(due),
                ToastEffect::Pulse(_) => {}
            }
        }
        closed_any
    }

    fn sync_wake(&self, tx: &mut Tx) {
        if let Some(due) = self.stack.next_due() {
            tx.wake_at(due);
        }
    }

    fn apply_effects(&self, effects: impl IntoIterator<Item = ToastEffect>, tx: &mut Tx) {
        for eff in effects {
            if let ToastEffect::WakeAt(due) = eff {
                tx.wake_at(due);
            }
        }
    }
}

/// Merender seluruh toast aktif ke layer overlay root melalui `rune_kit::ToastRegion`.
pub fn view<S: 'static>(
    queue: &ToastQueue,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
    project: impl Fn(&mut S) -> &mut ToastQueue + Copy + 'static,
) {
    if queue.is_empty() {
        return;
    }

    let mut region = ToastRegion::new();
    for entry in queue.entries() {
        let msg = &entry.options;
        let (kind_icon, kind_color, role) = match msg.kind {
            ToastKind::Success => (&glyphs::CIRCLE_CHECK, t.success, "status"),
            ToastKind::Error => (&icons::ALERT, t.danger, "alert"),
            ToastKind::Info => (&glyphs::INFO, t.accent, "status"),
        };

        let id = entry.id;
        let mut toast = Toast::new(entry.key.clone(), msg.title.clone())
            .width(360.0)
            .wrap_title(true)
            .role(role)
            .lead(icon(kind_icon, 16.0).color(kind_color))
            .progress_color(kind_color)
            .on_close(move |s: &mut S| {
                project(s).dismiss(id);
            })
            .on_hover_change(move |s: &mut S, over, tx| {
                project(s).set_pointer_hover(over, tx);
            })
            .on_focus_within_change(move |s: &mut S, focused, tx| {
                project(s).set_pointer_hover(focused, tx);
            });

        if let Some(detail) = msg.detail.as_deref() {
            toast = toast.description(detail);
        }
        if let Some(total_secs) = msg.duration_secs {
            toast = toast.countdown(entry.timer, total_secs, queue.clock());
        }

        region = region.toast(toast.build(k));
    }

    overlays.push(region.build(k));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ThemeId, theme_tokens};
    use rune::{App, AppSpec, Cx, Env, col};

    #[derive(Default)]
    struct ToastTestState {
        toasts: ToastQueue,
    }

    fn test_view(s: &ToastTestState, _: &mut Cx<ToastTestState>) -> El {
        let t = theme_tokens(ThemeId::Terang);
        let k = t.to_kit();
        let mut overlays = Vec::new();
        view(
            &s.toasts,
            &t,
            &k,
            &mut overlays,
            |st: &mut ToastTestState| &mut st.toasts,
        );
        rune_kit::root(col().w_full().h_full(), overlays)
    }

    fn test_poll(s: &mut ToastTestState, now: f64, tx: &mut Tx) -> bool {
        s.toasts.tick(now, tx)
    }

    fn test_spec() -> AppSpec<ToastTestState> {
        AppSpec {
            poll: Some(test_poll),
            ..AppSpec::new("ToastTest", (800.0, 600.0), ToastTestState::default, test_view)
        }
    }

    #[test]
    fn headless_toast_appears_and_auto_dismisses_after_duration() {
        let mut rt = App::new(test_spec()).headless_runtime((800.0, 600.0), Env::default());
        rt.frame(0.0);
        assert!(rt.state.toasts.is_empty());

        rt.update(|s, tx| {
            s.toasts
                .success("Berhasil disimpan", Some("Data layanan diperbarui.".into()), tx);
        });
        rt.frame(0.0);
        assert_eq!(rt.state.toasts.entries().len(), 1);
        assert!(rt.find("toast-1").is_some());

        // Sebelum 6 detik, toast masih tampil
        rt.frame(5.0);
        assert_eq!(rt.state.toasts.entries().len(), 1);
        assert!(rt.find("toast-1").is_some());

        // Lewat 6 detik, toast hilang otomatis
        rt.frame(1.5);
        assert!(rt.state.toasts.is_empty());
        assert!(rt.find("toast-1").is_none());
    }

    #[test]
    fn headless_error_toast_persists_until_close_button_clicked() {
        let mut rt = App::new(test_spec()).headless_runtime((800.0, 600.0), Env::default());
        rt.frame(0.0);

        rt.update(|s, tx| {
            s.toasts
                .error("Gagal menyimpan", Some("Basis data terkunci.".into()), tx);
        });
        rt.frame(0.0);
        assert!(rt.find("toast-1").is_some());

        // Toast error tetap ada meski waktu lewat > 6 detik
        rt.frame(12.0);
        assert_eq!(rt.state.toasts.entries().len(), 1);
        assert!(rt.find("toast-1").is_some());

        // Klik tombol tutup pada toast
        let (cx, cy) = rt.find("close").expect("tombol tutup toast");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.016);
        assert!(rt.state.toasts.is_empty());
        assert!(rt.find("toast-1").is_none());
    }
}
