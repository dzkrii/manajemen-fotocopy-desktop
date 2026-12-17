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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ThemeId, theme_tokens};
    use crate::widgets::primary_button_skin;
    use rune::{Cx, Env, Runtime, col};
    use rune_kit::Button;

    #[test]
    fn headless_empty_state_renders_copy_and_action() {
        struct State {
            clicked: usize,
        }

        fn view(_: &State, _: &mut Cx<State>) -> El {
            let t = theme_tokens(ThemeId::Terang);
            let k = t.to_kit();
            let action = Button::new("Tambah Layanan")
                .skin(primary_button_skin(&t, &k))
                .on_press(|s: &mut State| s.clicked += 1)
                .build(&k)
                .key("empty-act");
            col().w(600.0).padding(16.0).child(
                EmptyState::new("Belum ada layanan")
                    .key("empty")
                    .description("Tambahkan layanan pertama untuk memulai transaksi.")
                    .action(action)
                    .build(&t),
            )
        }

        let mut rt = Runtime::new(State { clicked: 0 }, view, (600.0, 300.0), Env::default())
            .strict_keys(true);
        rt.frame(0.0);
        assert!(rt.find("empty").is_some());
        let (ax, ay) = rt.find("empty-act").expect("tombol aksi empty state");
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(0.016);
        assert_eq!(rt.state.clicked, 1);
    }
}
