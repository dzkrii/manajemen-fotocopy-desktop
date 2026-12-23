//! Dialog konfirmasi dengan dukungan aksi destruktif dan input alasan opsional (porting `ConfirmDialog.svelte`).

use std::rc::Rc;

use rune::{El, IntoPressHandler, TextEdit, TextStyle, Tx, TxHandler, col, row, text};
use rune_kit::{Button, Field, Kit, TextInput};

use crate::theme::ThemeTokens;
use crate::widgets::modal::Modal;
use crate::widgets::{danger_button_skin, primary_button_skin, secondary_button_skin};

type ReasonBuilder = Box<dyn FnOnce(&Kit, String, String, bool) -> El>;
type CancelAttach = Box<dyn FnOnce(Modal) -> Modal>;

/// Dialog konfirmasi modal dengan tombol Batal/Konfirmasi dan opsional kolom alasan.
pub struct ConfirmDialog {
    key: String,
    open: bool,
    title: String,
    message: String,
    confirm_label: String,
    cancel_label: String,
    danger: bool,
    busy: bool,
    reason_label: String,
    reason_placeholder: String,
    reason_builder: Option<ReasonBuilder>,
    on_confirm: Option<TxHandler>,
    on_cancel_btn: Option<TxHandler>,
    on_cancel_modal: Option<CancelAttach>,
}

impl ConfirmDialog {
    /// Membuat dialog konfirmasi baru.
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            open: false,
            title: title.into(),
            message: message.into(),
            confirm_label: "Konfirmasi".to_string(),
            cancel_label: "Batal".to_string(),
            danger: false,
            busy: false,
            reason_label: "Alasan (opsional)".to_string(),
            reason_placeholder: "Contoh: salah input jumlah / pelanggan batal".to_string(),
            reason_builder: None,
            on_confirm: None,
            on_cancel_btn: None,
            on_cancel_modal: None,
        }
    }

    /// Menentukan apakah dialog terbuka.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Mengubah label tombol konfirmasi (default `"Konfirmasi"`).
    pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
        self.confirm_label = label.into();
        self
    }

    /// Mengubah label tombol batal (default `"Batal"`).
    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = label.into();
        self
    }

    /// Menandai aksi sebagai destruktif sehingga tombol konfirmasi memakai warna bahaya.
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Menandai proses sedang berjalan; tombol aksi dinonaktifkan dan label menjadi `"Memproses…"`.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Mengubah label kolom alasan (default `"Alasan (opsional)"`).
    pub fn reason_label(mut self, label: impl Into<String>) -> Self {
        self.reason_label = label.into();
        self
    }

    /// Mengubah placeholder kolom alasan.
    pub fn reason_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.reason_placeholder = placeholder.into();
        self
    }

    /// Mengaktifkan kolom input alasan yang terikat ke `TextEdit` pada state.
    pub fn with_reason<S: 'static>(
        mut self,
        edit: &TextEdit,
        on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    ) -> Self {
        let edit_snapshot = edit.clone();
        let field_key = format!("{}-reason", self.key);
        self.reason_builder = Some(Box::new(move |k: &Kit, label: String, placeholder: String, busy: bool| {
            Field::new()
                .label(label.clone())
                .control(
                    TextInput::new(&edit_snapshot)
                        .label(label)
                        .placeholder(placeholder)
                        .width(None)
                        .disabled(busy)
                        .on_edit(on_edit)
                        .build(k)
                        .key(field_key),
                )
                .build(k)
        }));
        self
    }

    /// Menetapkan callback saat tombol konfirmasi ditekan.
    pub fn on_confirm<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_confirm = Some(handler.into_tx_handler());
        self
    }

    /// Menetapkan callback saat tombol batal ditekan atau dialog ditutup.
    pub fn on_cancel<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_cancel_tx(move |s: &mut S, _: &mut Tx| f(s))
    }

    /// Varian [`Self::on_cancel`] yang turut menerima [`Tx`].
    pub fn on_cancel_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let cb = Rc::new(f);
        let cb_btn = Rc::clone(&cb);
        self.on_cancel_btn = Some(TxHandler::new(move |s: &mut S, tx: &mut Tx| cb_btn(s, tx)));
        self.on_cancel_modal = Some(Box::new(move |m: Modal| {
            m.on_close_tx(move |s: &mut S, tx: &mut Tx| cb(s, tx))
        }));
        self
    }

    /// Merender dialog konfirmasi ke layer overlay root ketika `open` bernilai `true`.
    pub fn build(self, t: &ThemeTokens, k: &Kit, overlays: &mut Vec<El>) {
        if !self.open {
            return;
        }

        let busy = self.busy;
        let cancel_key = format!("{}-cancel", self.key);
        let confirm_key = format!("{}-confirm", self.key);

        let mut cancel_btn = Button::new(self.cancel_label)
            .skin(secondary_button_skin(t, k))
            .disabled(busy);
        if let Some(cb) = self.on_cancel_btn {
            cancel_btn = cancel_btn.on_press(cb);
        }

        let confirm_text = if busy {
            "Memproses…".to_string()
        } else {
            self.confirm_label
        };
        let confirm_skin = if self.danger {
            danger_button_skin(t, k)
        } else {
            primary_button_skin(t, k)
        };
        let mut confirm_btn = Button::new(confirm_text).skin(confirm_skin).disabled(busy);
        if let Some(cb) = self.on_confirm {
            confirm_btn = confirm_btn.on_press(cb);
        }

        let footer = row()
            .gap(8.0)
            .items_center()
            .child(cancel_btn.build(k).key(cancel_key))
            .child(confirm_btn.build(k).key(confirm_key));

        let mut modal = Modal::new(self.key, self.title)
            .open(true)
            .width(460.0)
            .role("alertdialog")
            .danger(self.danger)
            .show_close_button(false)
            .close_on_backdrop(!busy)
            .close_disabled(busy)
            .footer(footer);

        if let Some(attach_cancel) = self.on_cancel_modal {
            modal = attach_cancel(modal);
        }

        if let Some(build_reason) = self.reason_builder {
            let body = col()
                .w_full()
                .gap(12.0)
                .child(
                    text(self.message)
                        .font(TextStyle::new(13.0, 400.0))
                        .color(t.text_secondary)
                        .wrap(),
                )
                .child(build_reason(
                    k,
                    self.reason_label,
                    self.reason_placeholder,
                    busy,
                ));
            modal = modal.child(body);
        } else {
            modal = modal.description(self.message);
        }

        modal.build(k, overlays);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ThemeId, theme_tokens};
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};

    struct ConfirmTestState {
        open: bool,
        busy: bool,
        with_reason: bool,
        reason: TextEdit,
        confirmed: usize,
        cancelled: usize,
    }

    impl Default for ConfirmTestState {
        fn default() -> Self {
            Self {
                open: true,
                busy: false,
                with_reason: false,
                reason: TextEdit::new(""),
                confirmed: 0,
                cancelled: 0,
            }
        }
    }

    fn view(s: &ConfirmTestState, _: &mut Cx<ConfirmTestState>) -> El {
        let t = theme_tokens(ThemeId::Terang);
        let k = t.to_kit();
        let mut overlays = Vec::new();
        let mut dlg = ConfirmDialog::new(
            "dlg",
            "Hapus layanan ini?",
            "Layanan yang dihapus tidak dapat dipakai di transaksi baru.",
        )
        .open(s.open)
        .danger(true)
        .busy(s.busy)
        .confirm_label("Hapus")
        .cancel_label("Batal")
        .on_confirm(|st: &mut ConfirmTestState| {
            st.confirmed += 1;
            st.open = false;
        })
        .on_cancel(|st: &mut ConfirmTestState| {
            st.cancelled += 1;
            st.open = false;
        });

        if s.with_reason {
            dlg = dlg.with_reason(&s.reason, |st: &mut ConfirmTestState| &mut st.reason);
        }
        dlg.build(&t, &k, &mut overlays);
        rune_kit::root(col().w_full().h_full(), overlays)
    }

    #[test]
    fn headless_confirm_dialog_invokes_confirm_cancel_escape_and_respects_busy() {
        let mut rt = Runtime::new(
            ConfirmTestState::default(),
            view,
            (800.0, 600.0),
            Env::default(),
        )
        .strict_keys(true);
        rt.frame(0.0);

        // Klik Konfirmasi -> memanggil on_confirm dan menutup dialog
        let (cx, cy) = rt.find("dlg-confirm").expect("tombol konfirmasi");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.016);
        assert_eq!(rt.state.confirmed, 1);
        assert!(!rt.state.open);
        assert!(rt.find("dlg-confirm").is_none());

        // Buka lagi lalu klik Batal -> memanggil on_cancel
        rt.update(|s, _| s.open = true);
        rt.frame(0.016);
        let (bx, by) = rt.find("dlg-cancel").expect("tombol batal");
        rt.pointer_down(bx, by);
        rt.pointer_up(bx, by);
        rt.frame(0.016);
        assert_eq!(rt.state.cancelled, 1);
        assert!(!rt.state.open);

        // Buka lagi lalu tekan Escape -> memanggil on_cancel
        rt.update(|s, _| s.open = true);
        rt.frame(0.016);
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.cancelled, 2);
        assert!(!rt.state.open);

        // Saat busy = true, tombol konfirmasi/batal dan Escape tidak memanggil callback
        rt.update(|s, _| {
            s.open = true;
            s.busy = true;
        });
        rt.frame(0.016);
        let (cx, cy) = rt.find("dlg-confirm").expect("tombol konfirmasi saat busy");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.confirmed, 1);
        assert_eq!(rt.state.cancelled, 2);
        assert!(rt.state.open);
    }

    #[test]
    fn headless_confirm_dialog_with_reason_captures_input() {
        let mut rt = Runtime::new(
            ConfirmTestState {
                with_reason: true,
                ..Default::default()
            },
            view,
            (800.0, 600.0),
            Env::default(),
        )
        .strict_keys(true);
        rt.frame(0.0);

        let (rx, ry) = rt.find("dlg-reason").expect("input alasan");
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(0.016);
        for ch in "Salah cetak".chars() {
            rt.key(KeyEvent {
                key: Key::Text(ch.to_string()),
                mods: Mods::default(),
            });
        }
        rt.frame(0.016);
        assert_eq!(rt.state.reason.text, "Salah cetak");
    }
}
