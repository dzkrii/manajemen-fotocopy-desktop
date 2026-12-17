//! Kontrol paginasi tabel di bawah daftar (porting `Pager.svelte`).

use std::ops::Range;
use std::rc::Rc;

use rune::{El, TextStyle, Tx, row, text};
use rune_kit::{Button, Kit};

use crate::theme::ThemeTokens;
use crate::widgets::secondary_button_skin;

/// Hasil perhitungan rentang halaman dan batas indeks yang aman.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PagerMetrics {
    pub page: usize,
    pub total_pages: usize,
    pub total: usize,
    pub page_size: usize,
    /// Nomor urut item pertama pada halaman aktif (1-based, atau `0` saat `total == 0`).
    pub start: usize,
    /// Nomor urut item terakhir pada halaman aktif (1-based, atau `0` saat `total == 0`).
    pub end: usize,
}

impl PagerMetrics {
    /// Menghitung metrik paginasi dengan menjaga halaman tetap di rentang `1..=total_pages`.
    pub fn compute(page: usize, total: usize, page_size: usize) -> Self {
        let safe_size = page_size.max(1);
        let total_pages = if total == 0 {
            1
        } else {
            total.div_ceil(safe_size)
        };
        let safe_page = page.clamp(1, total_pages);
        let start = if total == 0 {
            0
        } else {
            (safe_page - 1) * safe_size + 1
        };
        let end = (safe_page * safe_size).min(total);
        Self {
            page: safe_page,
            total_pages,
            total,
            page_size: safe_size,
            start,
            end,
        }
    }

    /// Rentang indeks 0-based untuk memotong slice data (`&items[metrics.range()]`).
    pub fn range(self) -> Range<usize> {
        if self.total == 0 {
            0..0
        } else {
            (self.start - 1)..self.end
        }
    }

    /// Mengembalikan potongan slice data untuk halaman aktif.
    pub fn slice<T>(self, items: &[T]) -> &[T] {
        let r = self.range();
        let end = r.end.min(items.len());
        let start = r.start.min(end);
        &items[start..end]
    }
}

type PageHandler = Rc<dyn Fn(usize) -> rune::TxHandler>;

/// Komponen paginasi halaman (`Menampilkan X–Y dari Z`, tombol `Sebelumnya` & `Berikutnya`).
///
/// Tidak merender elemen apa pun jika total halaman hanya satu (sama seperti `Pager.svelte`).
pub struct Pager {
    key: String,
    metrics: PagerMetrics,
    label: String,
    on_page: Option<PageHandler>,
}

impl Pager {
    /// Membuat pager untuk data berjumlah `total` dengan ukuran halaman `page_size`.
    pub fn new(
        key: impl Into<String>,
        page: usize,
        total: usize,
        page_size: usize,
        label: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            metrics: PagerMetrics::compute(page, total, page_size),
            label: label.into(),
            on_page: None,
        }
    }

    /// Mengembalikan metrik halaman yang sudah dinormalisasi.
    pub fn metrics(&self) -> PagerMetrics {
        self.metrics
    }

    /// Menetapkan callback ketika pengguna berpindah halaman.
    pub fn on_page<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_page = Some(Rc::new(move |target_page: usize| {
            let cb = Rc::clone(&cb);
            rune::TxHandler::new(move |s: &mut S, tx: &mut Tx| cb(s, target_page, tx))
        }));
        self
    }

    /// Merender pager jika halaman lebih dari 1, atau `None` bila cukup satu halaman.
    pub fn build(self, t: &ThemeTokens, k: &Kit) -> Option<El> {
        let m = self.metrics;
        if m.total_pages <= 1 {
            return None;
        }

        let prev_disabled = m.page <= 1;
        let next_disabled = m.page >= m.total_pages;
        let prev_page = m.page.saturating_sub(1).max(1);
        let next_page = (m.page + 1).min(m.total_pages);

        let mut prev_btn = Button::new("Sebelumnya")
            .skin(secondary_button_skin(t, k))
            .disabled(prev_disabled);
        let mut next_btn = Button::new("Berikutnya")
            .skin(secondary_button_skin(t, k))
            .disabled(next_disabled);

        if let Some(mk) = self.on_page {
            prev_btn = prev_btn.on_press(mk(prev_page));
            next_btn = next_btn.on_press(mk(next_page));
        }

        let count_text = format!("Menampilkan {}–{} dari {}", m.start, m.end, m.total);
        let page_text = format!("{} / {}", m.page, m.total_pages);

        let prev_el = prev_btn.build(k).key(format!("{}-prev", self.key));
        let next_el = next_btn.build(k).key(format!("{}-next", self.key));

        Some(
            row()
                .key(self.key)
                .role("navigation")
                .label(format!("Navigasi halaman {}", self.label))
                .w_full()
                .pt(12.0)
                .justify_between()
                .items_center()
                .gap(12.0)
                .child(
                    text(count_text)
                        .font(TextStyle::new(12.5, 500.0))
                        .color(t.text_secondary),
                )
                .child(
                    row()
                        .gap(8.0)
                        .items_center()
                        .child(prev_el)
                        .child(
                            text(page_text)
                                .font(TextStyle::new(12.5, 600.0))
                                .color(t.text_secondary),
                        )
                        .child(next_el),
                ),
        )
    }
}
