//! Dialog "Import dari Excel" yang dipakai bersama oleh halaman Stok dan Layanan.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use fotocopy_core::Host;
use fotocopy_core::impor::{Berkas, Ringkasan};
use rune::{El, col, el, row, spacer, text};
use rune_kit::{Button, Callout, Kit};

use crate::backend::UiError;
use crate::host::DesktopHost;
use crate::pages::{body_style, on_enter_page};
use crate::theme::ThemeTokens;
use crate::widgets::{Modal, primary_button_skin, secondary_button_skin};
use crate::{AppState, app_ctx, icons};

const NAMA_TEMPLATE: &str = "Template import fotocopy.xlsx";
/// Batas baris galat yang digambar supaya dialog tetap ringan untuk berkas yang rusak parah.
const BATAS_GALAT: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kerja {
    Template,
    Periksa,
    Simpan,
}

/// Berkas pilihan pengguna beserta hasil pemeriksaannya.
#[derive(Clone, Debug)]
pub struct Pilihan {
    pub path: PathBuf,
    pub isi: Arc<Berkas>,
    pub ringkasan: Ringkasan,
}

#[derive(Default)]
pub struct ImporState {
    pub open: bool,
    pub kerja: Option<Kerja>,
    pub template: Option<PathBuf>,
    pub pilihan: Option<Pilihan>,
    /// Berkas terakhir yang gagal dibaca, supaya bisa diperiksa ulang tanpa memilih lagi.
    pub gagal: Option<(PathBuf, UiError)>,
    pub simpan_path_override: Option<PathBuf>,
    pub pilih_path_override: Option<PathBuf>,
}

impl ImporState {
    fn siap(&self) -> bool {
        self.kerja.is_none()
            && self
                .pilihan
                .as_ref()
                .is_some_and(|p| p.ringkasan.galat.is_empty() && p.ringkasan.total() > 0)
    }

    fn path_terakhir(&self) -> Option<PathBuf> {
        self.pilihan
            .as_ref()
            .map(|p| p.path.clone())
            .or_else(|| self.gagal.as_ref().map(|(p, _)| p.clone()))
    }
}

/// Tombol pembuka dialog untuk header halaman dan keadaan kosong.
pub fn tombol_buka(key: &'static str, t: &ThemeTokens, k: &Kit) -> El {
    Button::new("Import Excel")
        .skin(secondary_button_skin(t, k))
        .icon(&icons::UPLOAD)
        .on_press(buka)
        .build(k)
        .key(key)
}

fn buka(s: &mut AppState) {
    s.impor.open = true;
    s.impor.pilihan = None;
    s.impor.gagal = None;
    s.impor.template = None;
}

fn tutup(s: &mut AppState) {
    if s.impor.kerja.is_none() {
        s.impor.open = false;
    }
}

fn nama_berkas(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn unduh_template(s: &mut AppState) {
    if s.impor.kerja.is_some() {
        return;
    }
    s.impor.kerja = Some(Kerja::Template);
    let tujuan = s.impor.simpan_path_override.take();
    let mulai = app_ctx::run_job(
        s,
        "impor.template",
        move |b| {
            let dipilih = tujuan.or_else(|| {
                rfd::FileDialog::new()
                    .add_filter("Excel", &["xlsx"])
                    .set_file_name(NAMA_TEMPLATE)
                    .save_file()
            });
            let Some(mut path) = dipilih else {
                return Ok(None);
            };
            if path.extension().is_none() {
                path.set_extension("xlsx");
            }
            b.impor_template(&path)?;
            Ok(Some(path))
        },
        |s, tx, hasil| {
            s.impor.kerja = None;
            match hasil {
                Ok(Some(path)) => s.impor.template = Some(path),
                Ok(None) => {}
                Err(err) => app_ctx::toast_error(s, tx, "Gagal menyimpan template", &err),
            }
            true
        },
    );
    if !mulai {
        s.impor.kerja = None;
    }
}

fn buka_template(s: &mut AppState) {
    let Some(path) = s.impor.template.clone() else {
        return;
    };
    let _ = app_ctx::run_job(
        s,
        "impor.buka_template",
        move |_| {
            DesktopHost
                .open_url(&path.to_string_lossy())
                .map_err(|e| UiError::from(format!("Buka berkasnya dari folder Anda. ({e})")))
        },
        |s, tx, hasil| match hasil {
            Ok(()) => false,
            Err(err) => {
                app_ctx::toast_error(s, tx, "Template tidak bisa dibuka", &err);
                true
            }
        },
    );
}

/// Memeriksa berkas. Tanpa `path`, pengguna memilih berkas lewat dialog sistem.
fn periksa(s: &mut AppState, path: Option<PathBuf>) {
    if s.impor.kerja.is_some() {
        return;
    }
    s.impor.kerja = Some(Kerja::Periksa);
    let path = path.or_else(|| s.impor.pilih_path_override.take());
    let mulai = app_ctx::run_job(
        s,
        "impor.periksa",
        move |b| {
            let dipilih = path.or_else(|| {
                rfd::FileDialog::new()
                    .add_filter("Excel", &["xlsx"])
                    .pick_file()
            });
            Ok(dipilih.map(|path| {
                let hasil = b.impor_periksa(&path);
                (path, hasil)
            }))
        },
        |s, tx, hasil| {
            s.impor.kerja = None;
            match hasil {
                Ok(Some((path, Ok((isi, ringkasan))))) => {
                    s.impor.gagal = None;
                    s.impor.pilihan = Some(Pilihan {
                        path,
                        isi: Arc::new(isi),
                        ringkasan,
                    });
                }
                Ok(Some((path, Err(err)))) => {
                    s.impor.pilihan = None;
                    s.impor.gagal = Some((path, err));
                }
                Ok(None) => {}
                Err(err) => app_ctx::toast_error(s, tx, "Gagal memeriksa berkas", &err),
            }
            true
        },
    );
    if !mulai {
        s.impor.kerja = None;
    }
}

fn simpan(s: &mut AppState) {
    if !s.impor.siap() {
        return;
    }
    let Some(isi) = s.impor.pilihan.as_ref().map(|p| Arc::clone(&p.isi)) else {
        return;
    };
    s.impor.kerja = Some(Kerja::Simpan);
    let mulai = app_ctx::run_job(
        s,
        "impor.simpan",
        move |b| b.impor_terapkan(&isi),
        |s, tx, hasil| {
            s.impor.kerja = None;
            match hasil {
                Ok(r) => {
                    s.impor.open = false;
                    s.impor.pilihan = None;
                    s.toasts.success(
                        format!("{} data berhasil diimport", r.total()),
                        Some(rincian(&r)),
                        tx,
                    );
                    on_enter_page(s, s.active_page);
                }
                Err(err) => app_ctx::toast_error(s, tx, "Import dibatalkan", &err),
            }
            true
        },
    );
    if !mulai {
        s.impor.kerja = None;
    }
}

fn baru_dan_diperbarui(baru: usize, diperbarui: usize) -> String {
    match (baru, diperbarui) {
        (0, 0) => "Tidak ada".into(),
        (b, 0) => format!("{b} baru"),
        (0, d) => format!("{d} diperbarui"),
        (b, d) => format!("{b} baru, {d} diperbarui"),
    }
}

fn rincian(r: &Ringkasan) -> String {
    let mut bagian = Vec::new();
    if r.jumlah_stok() > 0 {
        let isi = baru_dan_diperbarui(r.stok_baru, r.stok_diperbarui);
        bagian.push(format!("Stok: {isi}."));
    }
    if r.jumlah_layanan() > 0 {
        let isi = baru_dan_diperbarui(r.layanan_baru, r.layanan_diperbarui);
        bagian.push(format!("Layanan: {isi}."));
    }
    bagian.join(" ")
}

fn langkah(judul: &str, isi: String, tombol: Vec<El>, t: &ThemeTokens) -> El {
    row()
        .w_full()
        .gap(16.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(4.0)
                .child(
                    text(judul)
                        .font(body_style(14.0, 600.0))
                        .color(t.text_primary),
                )
                .child(
                    text(isi)
                        .font(body_style(13.0, 400.0))
                        .color(t.text_muted)
                        .wrap_anywhere(),
                ),
        )
        .child(row().gap(8.0).children(tombol))
}

fn baris_hasil(label: &str, isi: String, t: &ThemeTokens) -> El {
    row()
        .w_full()
        .gap(12.0)
        .child(
            col().w(72.0).child(
                text(label)
                    .font(body_style(13.0, 400.0))
                    .color(t.text_muted),
            ),
        )
        .child(
            text(isi)
                .font(body_style(13.0, 600.0))
                .color(t.text_primary),
        )
}

fn hasil_siap(r: &Ringkasan, t: &ThemeTokens) -> El {
    let mut catatan = String::new();
    if r.stok_diperbarui > 0 {
        catatan.push_str("Jumlah stok dan modal yang sudah tercatat tidak berubah. ");
    }
    if r.tanpa_modal > 0 {
        catatan.push_str(&format!(
            "Modal {} barang belum diisi, jadi labanya belum bisa dihitung. ",
            r.tanpa_modal
        ));
    }
    catatan.push_str("Cadangan data dibuat otomatis sebelum import.");
    col()
        .key("impor-siap")
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(6.0)
        .fill(t.bg_subtle)
        .border(1.0, t.border)
        .child(baris_hasil(
            "Stok",
            baru_dan_diperbarui(r.stok_baru, r.stok_diperbarui),
            t,
        ))
        .child(baris_hasil(
            "Layanan",
            baru_dan_diperbarui(r.layanan_baru, r.layanan_diperbarui),
            t,
        ))
        .child(
            text(catatan)
                .font(body_style(13.0, 400.0))
                .color(t.text_muted)
                .wrap(),
        )
}

fn hasil_galat(r: &Ringkasan, t: &ThemeTokens, k: &Kit) -> El {
    let mut daftar = col()
        .key("impor-galat")
        .w_full()
        .radius(6.0)
        .border(1.0, t.border);
    for (i, g) in r.galat.iter().take(BATAS_GALAT).enumerate() {
        if i > 0 {
            daftar = daftar.child(el().w_full().h(1.0).fill(t.border));
        }
        daftar = daftar.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(12.0)
                .child(
                    col().w(124.0).child(
                        text(format!("{}, baris {}", g.lembar, g.baris))
                            .font(body_style(13.0, 600.0))
                            .color(t.text_primary),
                    ),
                )
                .child(
                    col().grow(1.0).shrink().min_w(0.0).child(
                        text(&g.pesan)
                            .font(body_style(13.0, 400.0))
                            .color(t.text_secondary)
                            .wrap_anywhere(),
                    ),
                ),
        );
    }
    let mut isi = col()
        .w_full()
        .gap(12.0)
        .child(
            Callout::danger()
                .role("alert")
                .title(format!("{} isian perlu diperbaiki", r.galat.len()))
                .description(
                    "Belum ada data yang tersimpan. Perbaiki di Excel, simpan, lalu klik Periksa ulang.",
                )
                .build(k),
        )
        .child(daftar);
    if r.galat.len() > BATAS_GALAT {
        isi = isi.child(
            text(format!(
                "{} isian lain belum ditampilkan.",
                r.galat.len() - BATAS_GALAT
            ))
            .font(body_style(13.0, 400.0))
            .color(t.text_muted),
        );
    }
    isi
}

pub fn render_modal(s: &AppState, t: &ThemeTokens, k: &Kit, overlays: &mut Vec<El>) {
    let st = &s.impor;
    if !st.open {
        return;
    }
    let sibuk = st.kerja.is_some();
    let sekunder = |label: &str| {
        Button::new(label)
            .skin(secondary_button_skin(t, k))
            .disabled(sibuk)
    };

    let mut tombol_template = Vec::new();
    let isi_template = match &st.template {
        Some(path) => {
            tombol_template.push(
                sekunder("Buka template")
                    .on_press(buka_template)
                    .build(k)
                    .key("impor-buka-template"),
            );
            format!("Tersimpan di {}", path.display())
        }
        None => {
            let label = if st.kerja == Some(Kerja::Template) {
                "Menyimpan…"
            } else {
                "Unduh template"
            };
            tombol_template.push(
                sekunder(label)
                    .icon(&icons::DOWNLOAD)
                    .on_press(unduh_template)
                    .build(k)
                    .key("impor-template"),
            );
            "Petunjuk dan contoh isian ada di lembar pertama.".to_string()
        }
    };

    let terakhir = st.path_terakhir();
    let isi_pilih = match &terakhir {
        Some(path) => nama_berkas(path),
        None => "Isinya diperiksa dulu, belum langsung tersimpan.".to_string(),
    };
    let label_pilih = match (st.kerja, &terakhir) {
        (Some(Kerja::Periksa), _) => "Memeriksa…",
        (_, Some(_)) => "Ganti berkas",
        _ => "Pilih berkas Excel",
    };
    let mut pilih = Button::new(label_pilih)
        .disabled(sibuk)
        .on_press(|s: &mut AppState| periksa(s, None));
    pilih = pilih.skin(if terakhir.is_none() {
        primary_button_skin(t, k)
    } else {
        secondary_button_skin(t, k)
    });

    let mut body = col()
        .w_full()
        .gap(16.0)
        .child(langkah(
            "1. Isi template Excel",
            isi_template,
            tombol_template,
            t,
        ))
        .child(el().w_full().h(1.0).fill(t.border))
        .child(langkah(
            "2. Pilih berkas yang sudah diisi",
            isi_pilih,
            vec![pilih.build(k).key("impor-pilih")],
            t,
        ));

    let mut perlu_periksa_ulang = false;
    if let Some((_, err)) = &st.gagal {
        perlu_periksa_ulang = true;
        body = body.child(
            app_ctx::error_banner("impor-gagal", "Berkas belum bisa dipakai", err).build(t, k),
        );
    } else if let Some(p) = &st.pilihan {
        let r = &p.ringkasan;
        if !r.galat.is_empty() {
            perlu_periksa_ulang = true;
            body = body.child(hasil_galat(r, t, k));
        } else if r.total() == 0 {
            perlu_periksa_ulang = true;
            body = body.child(
                Callout::warning()
                    .title("Belum ada data di berkas ini")
                    .description("Isi lembar Stok atau Layanan, simpan, lalu klik Periksa ulang.")
                    .build(k)
                    .key("impor-kosong"),
            );
        } else {
            body = body.child(hasil_siap(r, t));
        }
    }

    let mut footer = row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(spacer())
        .child(
            sekunder("Tutup")
                .on_press(tutup)
                .build(k)
                .key("impor-tutup"),
        );
    if perlu_periksa_ulang {
        footer = footer.child(
            Button::new(if st.kerja == Some(Kerja::Periksa) {
                "Memeriksa…"
            } else {
                "Periksa ulang"
            })
            .skin(primary_button_skin(t, k))
            .icon(&icons::REFRESH)
            .disabled(sibuk)
            .on_press(|s: &mut AppState| {
                let path = s.impor.path_terakhir();
                periksa(s, path);
            })
            .build(k)
            .key("impor-periksa-ulang"),
        );
    } else if let Some(p) = &st.pilihan {
        let label = if st.kerja == Some(Kerja::Simpan) {
            "Mengimport…".to_string()
        } else {
            format!("Import {} data", p.ringkasan.total())
        };
        footer = footer.child(
            Button::new(label)
                .skin(primary_button_skin(t, k))
                .disabled(!st.siap())
                .on_press(simpan)
                .build(k)
                .key("impor-simpan"),
        );
    }

    Modal::new("impor-modal", "Import dari Excel")
        .description("Isi stok dan layanan sekaligus lewat satu berkas.")
        .open(true)
        .width(600.0)
        .body_scrollable(true)
        .close_disabled(sibuk)
        .child(body)
        .footer(footer)
        .on_close(tutup)
        .build(k, overlays);
}
