//! Halaman Kasir untuk pencatatan transaksi cepat.

use rune::{Cx, El, KeyEvent, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::AppState;
use crate::format::{
    PaymentMethod, ServiceCategory, category_label, format_rupiah, format_rupiah_i64,
    payment_method_label,
};
use crate::pages::{body_style, info_row, page_header, placeholder_callout, section_card};
use crate::theme::ThemeTokens;

/// Sub-state khusus halaman Kasir (dikelola di file ini agar `lib.rs` tidak perlu diubah).
#[derive(Debug, Default)]
pub struct KasirState {}

/// Hook kosong untuk pintasan `/` atau `F2` (cari layanan); akan diisi oleh implementasi Kasir.
pub fn on_shortcut_cari_layanan(_s: &mut AppState, _tx: &mut Tx) -> bool {
    false
}

/// Hook kosong untuk pintasan `Ctrl+Enter` (bayar cepat); akan diisi oleh implementasi Kasir.
pub fn on_shortcut_bayar_cepat(_s: &mut AppState, _tx: &mut Tx) -> bool {
    false
}

/// Menangani event keyboard yang tidak ditangani kontrol terfokus di halaman Kasir.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

fn category_pill(cat: ServiceCategory, t: &ThemeTokens) -> El {
    let accent = match cat {
        ServiceCategory::Fotocopy => t.categories.fotocopy,
        ServiceCategory::Print => t.categories.print,
        ServiceCategory::Scan => t.categories.scan,
        ServiceCategory::Jilid => t.categories.jilid,
        ServiceCategory::Laminating => t.categories.laminating,
        ServiceCategory::Atk | ServiceCategory::Lainnya => t.categories.atk,
    };
    el()
        .px(10.0)
        .py(5.0)
        .radius(999.0)
        .fill(accent.bg)
        .border(1.0, accent.border)
        .child(
            text(category_label(cat))
                .font(body_style(12.5, 600.0))
                .color(accent.fg),
        )
}

/// Merender halaman Kasir.
pub fn view(
    _s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    _overlays: &mut Vec<El>,
) -> El {
    let sample_services = [
        ("Fotocopy Hitam Putih A4", ServiceCategory::Fotocopy, 300),
        ("Print Warna A4", ServiceCategory::Print, 1500),
        ("Scan Dokumen PDF", ServiceCategory::Scan, 2000),
        ("Jilid Lakban + Mika", ServiceCategory::Jilid, 5000),
        ("Laminating KTP / A4", ServiceCategory::Laminating, 4000),
    ];

    col()
        .key("page-kasir")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Kasir",
            "Catat transaksi fotocopy, print, jilid, dan penjualan ATK dengan cepat.",
            t,
        ))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .children(
                    [
                        ServiceCategory::Fotocopy,
                        ServiceCategory::Print,
                        ServiceCategory::Scan,
                        ServiceCategory::Jilid,
                        ServiceCategory::Laminating,
                        ServiceCategory::Atk,
                    ]
                    .into_iter()
                    .map(|c| category_pill(c, t)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(
                    section_card(t, k)
                        .grow(2.0)
                        .min_w(0.0)
                        .child(
                            text("Katalog Layanan (Contoh Tata Letak)")
                                .font(body_style(16.0, 700.0))
                                .color(t.text_primary),
                        )
                        .children(sample_services.into_iter().map(|(name, cat, price)| {
                            row()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .padding(10.0)
                                .radius(8.0)
                                .fill(t.bg_subtle)
                                .border(1.0, t.border)
                                .child(
                                    row()
                                        .gap(10.0)
                                        .items_center()
                                        .child(category_pill(cat, t))
                                        .child(
                                            text(name)
                                                .font(body_style(13.5, 600.0))
                                                .color(t.text_primary),
                                        ),
                                )
                                .child(
                                    text(format_rupiah_i64(price))
                                        .font(body_style(13.5, 700.0))
                                        .color(t.accent),
                                )
                        })),
                )
                .child(
                    section_card(t, k)
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text("Keranjang Transaksi")
                                .font(body_style(16.0, 700.0))
                                .color(t.text_primary),
                        )
                        .child(info_row("Jumlah item", "0 item", t))
                        .child(info_row(
                            "Metode bayar",
                            payment_method_label(PaymentMethod::Tunai),
                            t,
                        ))
                        .child(info_row("Total tagihan", &format_rupiah(Some(0.0)), t))
                        .child(placeholder_callout(
                            t,
                            k,
                            "Integrasi keranjang, harga bertingkat, dan cetak struk akan dihubungkan ke fotocopy-core.",
                        )),
                ),
        )
}

/// Dipanggil saat halaman dibuka (muat data awal lewat `app_ctx::run_job`).
pub fn on_enter(_s: &mut AppState) {}
