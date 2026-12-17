//! Dialog modal bersama di atas `rune_kit::Dialog` (porting `Modal.svelte`).

use rune::{El, KeyEvent, KeyHandler, Tx};
use rune_kit::{Dialog, IconButtonVariant, Kit};

type CloseAttach = Box<dyn FnOnce(Dialog) -> Dialog>;

/// Builder modal dengan tata letak dan perilaku aksesibilitas yang konsisten.
pub struct Modal {
    key: String,
    title: String,
    description: Option<String>,
    open: bool,
    width: f32,
    height: Option<f32>,
    role: &'static str,
    danger: bool,
    show_close_button: Option<bool>,
    close_on_backdrop: bool,
    close_disabled: bool,
    body_padded: bool,
    body_scrollable: bool,
    focus_return: Option<String>,
    children: Vec<El>,
    footer: Option<El>,
    on_close: Option<CloseAttach>,
    on_key: Option<KeyHandler>,
}

impl Modal {
    /// Membuat dialog modal baru dengan kunci unik `key` dan judul `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            description: None,
            open: false,
            width: 620.0,
            height: None,
            role: "dialog",
            danger: false,
            show_close_button: None,
            close_on_backdrop: true,
            close_disabled: false,
            body_padded: true,
            body_scrollable: false,
            focus_return: None,
            children: Vec::new(),
            footer: None,
            on_close: None,
            on_key: None,
        }
    }

    /// Menentukan apakah modal sedang terbuka.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Menetapkan teks deskripsi singkat di bawah judul modal.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Menetapkan lebar maksimum panel modal dalam satuan poin (default `620.0`).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Menetapkan tinggi tetap panel modal; jika tidak diisi, panel menyesuaikan konten (`fit`).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Menetapkan peran ARIA modal (`"dialog"` atau `"alertdialog"`).
    pub fn role(mut self, role: &'static str) -> Self {
        self.role = role;
        self
    }

    /// Menandai modal sebagai konteks aksi berbahaya (memengaruhi gaya tombol tutup).
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Menampilkan atau menyembunyikan tombol tutup di header (default: tampil jika tanpa footer).
    pub fn show_close_button(mut self, show: bool) -> Self {
        self.show_close_button = Some(show);
        self
    }

    /// Mengizinkan penutupan saat mengklik area latar belakang (`true` secara default).
    pub fn close_on_backdrop(mut self, allow: bool) -> Self {
        self.close_on_backdrop = allow;
        self
    }

    /// Menonaktifkan penutupan modal sementara proses sedang berjalan.
    pub fn close_disabled(mut self, disabled: bool) -> Self {
        self.close_disabled = disabled;
        self
    }

    /// Mengaktifkan padding bawaan di dalam badan modal (`true` secara default).
    pub fn body_padded(mut self, padded: bool) -> Self {
        self.body_padded = padded;
        self
    }

    /// Mengaktifkan pengguliran vertikal pada isi modal (`false` secara default).
    pub fn body_scrollable(mut self, scrollable: bool) -> Self {
        self.body_scrollable = scrollable;
        self
    }

    /// Kunci elemen yang menerima fokus kembali setelah modal ditutup.
    pub fn focus_return(mut self, trigger_key: impl Into<String>) -> Self {
        self.focus_return = Some(trigger_key.into());
        self
    }

    /// Menambahkan satu elemen anak ke badan modal.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    /// Menambahkan beberapa elemen anak ke badan modal.
    pub fn children(mut self, iter: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(iter);
        self
    }

    /// Menetapkan konten pita aksi di bagian bawah modal.
    pub fn footer(mut self, footer: El) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Menetapkan handler ketika modal ditutup (Escape, tombol tutup, atau klik luar).
    pub fn on_close<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_close_tx(move |s: &mut S, _: &mut Tx| f(s))
    }

    /// Varian [`Self::on_close`] yang turut menerima [`Tx`].
    pub fn on_close_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_close = Some(Box::new(move |dlg| dlg.on_close_tx(f)));
        self
    }

    /// Menetapkan handler tombol keyboard khusus pada panel modal.
    pub fn on_key<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static,
    ) -> Self {
        self.on_key = Some(KeyHandler::new(f));
        self
    }

    /// Merender modal ke layer overlay root ketika `open` bernilai `true`.
    pub fn build(self, k: &Kit, overlays: &mut Vec<El>) {
        if !self.open {
            return;
        }
        let show_close = self.show_close_button.unwrap_or(self.footer.is_none());
        let mut dlg = Dialog::new(self.key, self.title)
            .open(true)
            .role(self.role)
            .width(self.width)
            .body_padded(self.body_padded)
            .body_scrollable(self.body_scrollable)
            .close_label("Tutup")
            .close_button(show_close)
            .close_disabled(self.close_disabled)
            .click_outside(self.close_on_backdrop && !self.close_disabled)
            .close_variant(if self.danger {
                IconButtonVariant::Danger
            } else {
                IconButtonVariant::Ghost
            });

        dlg = match self.height {
            Some(h) => dlg.height(h),
            None => dlg.fit(),
        };

        if let Some(desc) = self.description {
            dlg = dlg.description(desc);
        }
        if let Some(ret) = self.focus_return {
            dlg = dlg.focus_return(ret);
        }
        for child in self.children {
            dlg = dlg.child(child);
        }
        if let Some(footer) = self.footer {
            dlg = dlg.footer(footer);
        }
        if let Some(attach_close) = self.on_close {
            dlg = attach_close(dlg);
        }
        if let Some(on_key) = self.on_key {
            dlg = dlg.on_key_handler(on_key);
        }

        dlg.build(k, overlays);
    }
}
