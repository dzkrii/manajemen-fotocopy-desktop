//! Banner pesan galat dengan tombol `Coba lagi` opsional (porting `ErrorBanner.svelte`).

use rune::{El, TextStyle, TxHandler, col, text};
use rune_kit::{Button, Callout, Kit};

use crate::theme::ThemeTokens;
use crate::widgets::secondary_button_skin;

/// Gaya tampilan [`ErrorBanner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ErrorBannerVariant {
    /// Banner peringatan sebaris di atas konten.
    #[default]
    Inline,
    /// Panel galat terpusat untuk menggantikan area data yang gagal dimuat.
    Empty,
}

/// Banner atau panel galat berbahasa Indonesia dengan aksi `Coba lagi` opsional.
pub struct ErrorBanner {
    key: Option<String>,
    title: Option<String>,
    message: String,
    variant: ErrorBannerVariant,
    on_retry: Option<TxHandler>,
}

impl ErrorBanner {
    /// Membuat banner galat dengan pesan `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            key: None,
            title: None,
            message: message.into(),
            variant: ErrorBannerVariant::Inline,
            on_retry: None,
        }
    }

    /// Menetapkan kunci elemen opsional.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Menetapkan judul galat opsional (untuk `Empty`, default `"Gagal memuat data."`).
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Memilih varian tampilan (`Inline` atau `Empty`).
    pub fn variant(mut self, variant: ErrorBannerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Menampilkan tombol `"Coba lagi"` yang memanggil handler `handler`.
    pub fn on_retry<M>(mut self, handler: impl rune::IntoPressHandler<M>) -> Self {
        self.on_retry = Some(handler.into_tx_handler());
        self
    }

    /// Merender banner galat sesuai token tema aktif.
    pub fn build(self, t: &ThemeTokens, k: &Kit) -> El {
        let retry_key = self
            .key
            .as_deref()
            .map(|prefix| format!("{prefix}-retry"))
            .unwrap_or_else(|| "error-retry".to_string());

        let retry_btn = self.on_retry.map(|cb| {
            Button::new("Coba lagi")
                .skin(secondary_button_skin(t, k))
                .on_press(cb)
                .build(k)
                .key(retry_key)
        });

        let mut el = match self.variant {
            ErrorBannerVariant::Inline => {
                let mut callout = Callout::danger()
                    .role("alert")
                    .description(self.message)
                    .wrap_anywhere();
                if let Some(title) = self.title {
                    callout = callout.title(title);
                }
                if let Some(btn) = retry_btn {
                    callout = callout.trailing(btn);
                }
                callout.build(k)
            }
            ErrorBannerVariant::Empty => {
                let heading = self.title.unwrap_or_else(|| "Gagal memuat data.".to_string());
                let mut panel = col()
                    .role("alert")
                    .w_full()
                    .px(20.0)
                    .py(40.0)
                    .gap(12.0)
                    .items_center()
                    .radius(10.0)
                    .fill(t.bg_subtle)
                    .border(1.0, t.border)
                    .child(
                        col()
                            .max_w(440.0)
                            .items_center()
                            .gap(4.0)
                            .child(
                                text(heading)
                                    .font(TextStyle::new(13.0, 600.0))
                                    .color(t.danger)
                                    .wrap(),
                            )
                            .child(
                                text(self.message)
                                    .font(TextStyle::new(13.0, 400.0))
                                    .color(t.text_secondary)
                                    .wrap(),
                            ),
                    );
                if let Some(btn) = retry_btn {
                    panel = panel.child(btn);
                }
                panel
            }
        };

        if let Some(key) = self.key {
            el = el.key(key);
        }
        el
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ThemeId, theme_tokens};
    use rune::{Cx, Env, Runtime, col};

    #[test]
    fn headless_error_banner_invokes_retry_in_both_variants() {
        struct State {
            retries: usize,
            variant: ErrorBannerVariant,
        }

        fn view(s: &State, _: &mut Cx<State>) -> El {
            let t = theme_tokens(ThemeId::Terang);
            let k = t.to_kit();
            col().w(640.0).padding(16.0).child(
                ErrorBanner::new("Gagal membaca basis data lokal.")
                    .key("err")
                    .variant(s.variant)
                    .on_retry(|st: &mut State| st.retries += 1)
                    .build(&t, &k),
            )
        }

        let mut rt = Runtime::new(
            State {
                retries: 0,
                variant: ErrorBannerVariant::Inline,
            },
            view,
            (640.0, 260.0),
            Env::default(),
        )
        .strict_keys(true);
        rt.frame(0.0);

        let (rx, ry) = rt.find("err-retry").expect("tombol coba lagi inline");
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(0.016);
        assert_eq!(rt.state.retries, 1);

        rt.update(|s, _| s.variant = ErrorBannerVariant::Empty);
        rt.frame(0.016);
        let (rx, ry) = rt.find("err-retry").expect("tombol coba lagi empty");
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(0.016);
        assert_eq!(rt.state.retries, 2);
    }
}
