//! Tampilan keadaan kosong untuk daftar dan tabel (porting `EmptyState.svelte`).

use rune::{El, Icon, TextStyle, col, icon, row, text};

use crate::icons;
use crate::theme::ThemeTokens;

/// Panel keadaan kosong dengan ikon, judul, deskripsi opsional, dan tombol aksi opsional.
pub struct EmptyState {
    key: Option<String>,
    title: String,
    description: Option<String>,
    icon: &'static Icon,
    actions: Vec<El>,
}

impl EmptyState {
    /// Membuat panel keadaan kosong dengan judul `title`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            key: None,
            title: title.into(),
            description: None,
            icon: &icons::INBOX,
            actions: Vec::new(),
        }
    }

    /// Menetapkan kunci elemen opsional.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Menetapkan deskripsi penjelas di bawah judul.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Mengganti ikon bawaan (`icons::INBOX`).
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = icon;
        self
    }

    /// Menambahkan tombol atau elemen aksi di bagian bawah.
    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    /// Merender `El` keadaan kosong sesuai token tema aktif.
    pub fn build(self, t: &ThemeTokens) -> El {
        let mut copy = col()
            .max_w(440.0)
            .items_center()
            .gap(4.0)
            .child(
                text(self.title)
                    .font(TextStyle::new(13.5, 600.0))
                    .color(t.text_secondary)
                    .wrap(),
            );
        if let Some(desc) = self.description {
            copy = copy.child(
                text(desc)
                    .font(TextStyle::new(13.0, 400.0))
                    .color(t.text_muted)
                    .wrap(),
            );
        }

        let mut root = col()
            .w_full()
            .px(20.0)
            .py(40.0)
            .gap(12.0)
            .items_center()
            .radius(10.0)
            .fill(t.bg_subtle)
            .border(1.0, t.border)
            .child(icon(self.icon, 20.0).color(t.text_muted))
            .child(copy);

        if !self.actions.is_empty() {
            root = root.child(row().pt(4.0).gap(8.0).items_center().children(self.actions));
        }
        if let Some(k) = self.key {
            root = root.key(k);
        }
        root
    }
}
