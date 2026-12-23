//! Halaman katalog layanan.

use fotocopy_core::{
    services::{PriceTier, Service, ServiceInput, StockUsage},
    stock::StockItem,
};
use rune::{Cx, El, KeyEvent, TextEdit, Tx, TextStyle, col, row, text};
use rune_kit::{
    Button, Cell, ControlSize, Field, Kit, Select, SelectOption, Table, TableColumn, TableState, TableStyle, TextInput,
};

use crate::backend::UiError;
use crate::format::{format_angka, format_rupiah_i64, parse_angka};
use crate::pages::{info_row, page_header, section_card};
use crate::theme::ThemeTokens;
use crate::widgets::{
    ConfirmDialog, EmptyState, Modal, Pager, PagerMetrics,
    danger_outline_button_skin, filter_button_skin, primary_button_skin, secondary_button_skin,
};
use crate::{AppState, app_ctx, icons, impor_ui};

#[derive(Default)]
pub struct TierForm {
    pub min: TextEdit,
    pub price: TextEdit,
}

#[derive(Default)]
pub struct UsageForm {
    pub stock_id: String,
    pub qty: TextEdit,
}

/// Data katalog dan status pemuatan halaman.
#[derive(Default)]
pub struct LayananState {
    pub services: Vec<Service>,
    pub stock: Vec<StockItem>,
    pub loading: bool,
    pub error: Option<UiError>,
    pub page: usize,
    pub search: TextEdit,
    pub category: String,
    pub active_only: bool,
    pub table: TableState,
    pub modal_open: bool,
    pub saving: bool,
    pub editing: Option<String>,
    pub name: TextEdit,
    pub form_category: TextEdit,
    pub unit: TextEdit,
    pub price: TextEdit,
    pub active: bool,
    pub form_error: Option<String>,
    pub tiers: Vec<TierForm>,
    pub usage: Vec<UsageForm>,
    pub usage_select_open: Option<usize>,
    pub form_select_open: Option<String>,
    pub delete_target: Option<String>,
    pub action_busy: bool,
}

impl LayananState {
    fn filtered(&self) -> Vec<&Service> {
        let query = self.search.text.trim().to_lowercase();
        self.services
            .iter()
            .filter(|v| {
                (!self.active_only || v.active)
                    && (self.category.is_empty() || self.category == v.category)
                    && (query.is_empty()
                        || v.name.to_lowercase().contains(&query)
                        || v.category.to_lowercase().contains(&query))
            })
            .collect()
    }
    fn visible(&self) -> Vec<&Service> {
        let items = self.filtered();
        let m = PagerMetrics::compute(self.page, items.len(), 20);
        m.slice(&items).to_vec()
    }
}

fn open_form(s: &mut AppState, id: Option<String>) {
    let existing = id
        .as_ref()
        .and_then(|id| s.layanan.services.iter().find(|v| &v.id == id));
    s.layanan.name = TextEdit::new(existing.map_or("", |v| &v.name));
    s.layanan.form_category = TextEdit::new(existing.map_or("fotocopy", |v| &v.category));
    s.layanan.unit = TextEdit::new(existing.map_or("lembar", |v| &v.unit));
    s.layanan.price = TextEdit::new(existing.map_or(500, |v| v.price).to_string());
    s.layanan.active = existing.is_none_or(|v| v.active);
    s.layanan.tiers = existing.map_or_else(Vec::new, |v| {
        v.tiers
            .iter()
            .map(|tier| TierForm {
                min: TextEdit::new(tier.min_qty.to_string()),
                price: TextEdit::new(tier.price.to_string()),
            })
            .collect()
    });
    s.layanan.usage = existing.map_or_else(Vec::new, |v| {
        v.stock_usage
            .iter()
            .map(|u| UsageForm {
                stock_id: u.stock_item_id.clone(),
                qty: TextEdit::new(format_angka(u.qty_per_unit, 9)),
            })
            .collect()
    });
    s.layanan.usage_select_open = None;
    s.layanan.form_select_open = None;
    s.layanan.editing = id;
    s.layanan.form_error = None;
    s.layanan.modal_open = true;
}

fn save(s: &mut AppState, _tx: &mut Tx) {
    if s.layanan.saving {
        return;
    }
    let name = s.layanan.name.text.trim().to_string();
    if name.is_empty() {
        s.layanan.form_error = Some("Isi nama layanan terlebih dahulu.".into());
        return;
    }
    let price = match parse_angka(&s.layanan.price.text) {
        Some(v) if v.is_finite() && v >= 0.0 && v.round() <= i64::MAX as f64 => v.round() as i64,
        _ => {
            s.layanan.form_error = Some("Isi harga dasar 0 atau lebih.".into());
            return;
        }
    };
    let mut tiers = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for tier in &s.layanan.tiers {
        let min = parse_angka(&tier.min.text)
            .filter(|v| v.is_finite() && *v >= 2.0 && v.round() <= i64::MAX as f64);
        let Some(min) = min else {
            s.layanan.form_error = Some("Minimal qty tier grosir adalah 2.".into());
            return;
        };
        let tier_price = parse_angka(&tier.price.text)
            .filter(|v| v.is_finite() && *v >= 0.0 && v.round() <= i64::MAX as f64);
        let Some(tier_price) = tier_price else {
            s.layanan.form_error = Some("Harga tier tidak boleh negatif.".into());
            return;
        };
        if !seen.insert(min.round() as i64) {
            s.layanan.form_error = Some(format!(
                "Minimal qty {min} sudah digunakan. Pilih angka lain."
            ));
            return;
        }
        tiers.push(PriceTier {
            id: String::new(),
            min_qty: min.round() as i64,
            price: tier_price.round() as i64,
        });
    }
    let mut usage = Vec::new();
    for u in &s.layanan.usage {
        if u.stock_id.is_empty() {
            s.layanan.form_error = Some("Pilih barang stok pada pemakaian stok.".into());
            return;
        }
        let qty = parse_angka(&u.qty.text).filter(|v| v.is_finite() && *v > 0.0);
        let Some(qty) = qty else {
            s.layanan.form_error = Some("Isi qty pemakaian stok per unit lebih dari 0.".into());
            return;
        };
        usage.push(StockUsage {
            id: String::new(),
            stock_item_id: u.stock_id.clone(),
            qty_per_unit: qty,
        });
    }
    let input = ServiceInput {
        id: s.layanan.editing.clone(),
        name,
        category: s.layanan.form_category.text.clone(),
        unit: s.layanan.unit.text.clone(),
        price,
        active: s.layanan.active,
        tiers,
        stock_usage: usage,
    };
    let editing = input.id.is_some();
    s.layanan.form_error = None;
    s.layanan.saving = true;
    if !app_ctx::run_job(
        s,
        "layanan.save",
        move |b| b.service_save(input),
        move |s, tx, result| {
            s.layanan.saving = false;
            match result {
                Ok(saved) => {
                    s.layanan.modal_open = false;
                    s.toasts.success(
                        if editing {
                            "Layanan diperbarui"
                        } else {
                            "Layanan ditambahkan"
                        },
                        Some(saved.name),
                        tx,
                    );
                    on_enter(s);
                }
                Err(err) => {
                    s.layanan.form_error = Some(err.message.clone());
                    app_ctx::toast_error(s, tx, "Gagal menyimpan layanan", &err);
                }
            }
            true
        },
    ) {
        s.layanan.saving = false;
        s.layanan.form_error = Some("Backend tidak tersedia".into());
    }
}

fn delete(s: &mut AppState) {
    if s.layanan.action_busy {
        return;
    }
    let Some(id) = s.layanan.delete_target.clone() else {
        return;
    };
    let name = s
        .layanan
        .services
        .iter()
        .find(|v| v.id == id)
        .map(|v| v.name.clone())
        .unwrap_or_default();
    s.layanan.action_busy = true;
    if !app_ctx::run_job(
        s,
        "layanan.delete",
        move |b| b.service_delete(id),
        move |s, tx, result| {
            s.layanan.action_busy = false;
            match result {
                Ok(()) => {
                    s.layanan.delete_target = None;
                    s.toasts.success("Layanan dihapus", Some(name), tx);
                    on_enter(s);
                }
                Err(err) => app_ctx::toast_error(s, tx, "Gagal menghapus layanan", &err),
            }
            true
        },
    ) {
        s.layanan.action_busy = false;
    }
}

fn toggle(s: &mut AppState, id: &str) {
    if s.layanan.action_busy {
        return;
    }
    let Some(v) = s.layanan.services.iter().find(|v| v.id == id) else {
        return;
    };
    let input = ServiceInput {
        id: Some(v.id.clone()),
        name: v.name.clone(),
        category: v.category.clone(),
        unit: v.unit.clone(),
        price: v.price,
        active: !v.active,
        tiers: v.tiers.clone(),
        stock_usage: v.stock_usage.clone(),
    };
    s.layanan.action_busy = true;
    if !app_ctx::run_job(
        s,
        "layanan.toggle",
        move |b| b.service_save(input),
        |s, tx, result| {
            s.layanan.action_busy = false;
            match result {
                Ok(saved) => {
                    s.toasts.success(
                        if saved.active {
                            "Layanan diaktifkan"
                        } else {
                            "Layanan dinonaktifkan"
                        },
                        Some(saved.name),
                        tx,
                    );
                    on_enter(s);
                }
                Err(err) => app_ctx::toast_error(s, tx, "Gagal mengubah status layanan", &err),
            }
            true
        },
    ) {
        s.layanan.action_busy = false;
    }
}

pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Memuat layanan termasuk yang nonaktif dan daftar bahan pada worker.
pub fn on_enter(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.layanan.loading = true;
    s.layanan.error = None;
    let started = app_ctx::run_job(
        s,
        "layanan.list",
        |b| Ok((b.services_list(true)?, b.stock_list()?)),
        |s, _tx, result| {
            s.layanan.loading = false;
            match result {
                Ok((services, stock)) => {
                    s.layanan.services = services;
                    s.layanan.stock = stock;
                }
                Err(err) => s.layanan.error = Some(err),
            }
            true
        },
    );
    if !started {
        s.layanan.loading = false;
    }
}

pub fn view(
    s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let state = &s.layanan;
    let items = state.filtered();
    let metrics = PagerMetrics::compute(state.page, items.len(), 20);
    let mut categories: Vec<String> = state.services.iter().map(|v| v.category.clone()).collect();
    categories.sort();
    categories.dedup();
    let mut filters = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("Tambah layanan")
                .skin(primary_button_skin(t, k))
                .icon(&icons::PLUS)
                .on_press(|s: &mut AppState| open_form(s, None))
                .build(k)
                .key("layanan-add"),
        )
        .child(impor_ui::tombol_buka("layanan-impor", t, k))
        .child(
            TextInput::new(&state.search)
                .label("Cari layanan")
                .placeholder("Cari layanan atau kategori…")
                .on_edit(|s: &mut AppState| &mut s.layanan.search)
                .on_change(|s: &mut AppState, _| s.layanan.page = 1)
                .build(k)
                .key("layanan-search"),
        );
    for (label, active_only) in [("Semua", false), ("Aktif", true)] {
        filters = filters.child(
            Button::new(label)
                .skin(filter_button_skin(t, k, state.active_only == active_only))
                .pressed(state.active_only == active_only)
                .on_press(move |s: &mut AppState| {
                    s.layanan.active_only = active_only;
                    s.layanan.page = 1;
                })
                .build(k),
        );
    }
    let mut category_filters = row().gap(8.0).child(
        Button::new("Semua kategori")
            .skin(filter_button_skin(t, k, state.category.is_empty()))
            .pressed(state.category.is_empty())
            .on_press(|s: &mut AppState| {
                s.layanan.category.clear();
                s.layanan.page = 1;
            })
            .build(k),
    );
    for category in categories {
        let value = category.clone();
        let active = state.category == category;
        category_filters = category_filters.child(
            Button::new(category)
                .skin(filter_button_skin(t, k, active))
                .pressed(active)
                .on_press(move |s: &mut AppState| {
                    s.layanan.category = value.clone();
                    s.layanan.page = 1;
                })
                .build(k),
        );
    }
    let mut content = col()
        .w_full()
        .gap(12.0)
        .child(filters)
        .child(category_filters);
    if state.loading {
        content = content.child(info_row("Status", "Memuat layanan...", t));
    } else if let Some(err) = &state.error {
        content = content.child(
            app_ctx::error_banner("layanan-error", "Gagal memuat layanan", err)
                .on_retry(|s: &mut AppState| on_enter(s))
                .build(t, k),
        );
    } else if items.is_empty() {
        let empty = if state.services.is_empty() {
            EmptyState::new("Belum ada layanan")
                .description("Tambahkan satu per satu, atau import sekaligus dari Excel.")
                .action(impor_ui::tombol_buka("layanan-empty-impor", t, k))
        } else {
            EmptyState::new("Tidak ada layanan yang cocok")
                .description("Coba kata kunci atau kategori lain.")
        };
        content = content.child(empty.key("layanan-empty").build(t));
    } else {
        let action_kit = k.clone();
        let action_theme = *t;
        let table = Table::new(
            |s: &AppState| &s.layanan.table,
            |s: &mut AppState| &mut s.layanan.table,
            |s: &AppState| s.layanan.visible().len(),
            |s: &AppState, i| std::borrow::Cow::Owned(s.layanan.visible()[i].id.clone()),
        )
        .name("Daftar layanan")
        // Jendela sempit menggulir kolom data; tombol aksi tetap terlihat.
        .scroll_wide(true)
        .frozen_trailing_columns(1)
        // Baris bawaan 28px terlalu pendek untuk tombol aksi 30px.
        .style(TableStyle {
            row_height: 40.0,
            ..TableStyle::from_kit(k)
        })
        .column(
            TableColumn::new("name", "Nama")
                .flex(2.0)
                .min(130.0)
                .sortable(),
        )
        .column(
            TableColumn::new("category", "Kategori")
                .flex(1.0)
                .min(100.0)
                .sortable(),
        )
        .column(TableColumn::new("unit", "Satuan").width(90.0).sortable())
        .column(
            TableColumn::new("price", "Harga dasar")
                .width(120.0)
                .sortable(),
        )
        .column(TableColumn::new("tiers", "Tier").width(70.0).sortable())
        .column(TableColumn::new("active", "Status").width(90.0).sortable())
        .column(TableColumn::new("actions", "Aksi").width(245.0))
        .cell(move |s: &AppState, i, column| {
            let visible = s.layanan.visible();
            let item = visible[i];
            if column == "actions" {
                let id = item.id.clone();
                let delete_id = id.clone();
                let toggle_id = id.clone();
                let is_active = item.active;
                return Cell::el(
                    row()
                        .gap(4.0)
                        .child(
                            Button::new("Ubah")
                                .control_size(ControlSize::Small)
                                .skin(secondary_button_skin(&action_theme, &action_kit))
                                .on_press(move |s: &mut AppState| open_form(s, Some(id.clone())))
                                .build(&action_kit),
                        )
                        .child(
                            Button::new(if is_active { "Nonaktif" } else { "Aktif" })
                                .control_size(ControlSize::Small)
                                .skin(secondary_button_skin(&action_theme, &action_kit))
                                .on_press(move |s: &mut AppState| toggle(s, &toggle_id))
                                .build(&action_kit),
                        )
                        .child(
                            Button::new("Hapus")
                                .control_size(ControlSize::Small)
                                .skin(danger_outline_button_skin(&action_theme, &action_kit))
                                .on_press(move |s: &mut AppState| {
                                    s.layanan.delete_target = Some(delete_id.clone())
                                })
                                .build(&action_kit),
                        ),
                );
            }
            Cell::text(match column {
                "name" => item.name.clone(),
                "category" => item.category.clone(),
                "unit" => item.unit.clone(),
                "price" => format_rupiah_i64(item.price),
                "tiers" => item.tiers.len().to_string(),
                "active" => if item.active { "Aktif" } else { "Nonaktif" }.to_string(),
                _ => "-".to_string(),
            })
        })
        .on_sort(|s: &mut AppState, column, dir, _| {
            s.layanan.services.sort_by(|a, b| {
                dir.apply(match column {
                    "name" => a.name.cmp(&b.name),
                    "category" => a.category.cmp(&b.category),
                    "unit" => a.unit.cmp(&b.unit),
                    "price" => a.price.cmp(&b.price),
                    "tiers" => a.tiers.len().cmp(&b.tiers.len()),
                    "active" => a.active.cmp(&b.active),
                    _ => std::cmp::Ordering::Equal,
                })
            });
            s.layanan.page = 1;
        })
        .build(s, k)
        .h(520.0);
        content = content.child(table).children(
            Pager::new("layanan-pager", metrics.page, items.len(), 20, "layanan")
                .on_page(|s: &mut AppState, page, _| s.layanan.page = page)
                .build(t, k),
        );
    }
    if let Some(id) = &state.delete_target {
        let name = state
            .services
            .iter()
            .find(|v| &v.id == id)
            .map_or("", |v| v.name.as_str());
        ConfirmDialog::new("layanan-delete", "Hapus layanan?", format!("Layanan \"{name}\" akan dihapus dari daftar aktif. Transaksi lama tetap aman tersimpan."))
            .open(true).danger(true).busy(state.action_busy).confirm_label("Hapus")
            .on_confirm(|s: &mut AppState| delete(s)).on_cancel(|s: &mut AppState| s.layanan.delete_target = None).build(t, k, overlays);
    }
    if state.modal_open {
        let mut select_overlays = Vec::new();
        let name = Field::new()
            .label("Nama layanan")
            .control(
                TextInput::new(&state.name)
                    .label("Nama layanan")
                    .width(None)
                    .on_edit(|s: &mut AppState| &mut s.layanan.name)
                    .build(k)
                    .key("layanan-name"),
            )
            .build(k);
        let category_options = [
            ("fotocopy", "Fotocopy"),
            ("print", "Print"),
            ("scan", "Scan"),
            ("jilid", "Jilid"),
            ("laminating", "Laminating"),
            ("atk", "ATK"),
            ("lainnya", "Lainnya"),
        ]
        .into_iter()
        .map(|(id, label)| SelectOption::new(id, label));
        let category = Field::new()
            .label("Kategori")
            .control(
                Select::options("layanan-category", category_options)
                    .label("Kategori")
                    .current(Some(&state.form_category.text))
                    .open(state.form_select_open.as_deref() == Some("category"))
                    .on_toggle(|s: &mut AppState| {
                        s.layanan.form_select_open =
                            if s.layanan.form_select_open.as_deref() == Some("category") {
                                None
                            } else {
                                Some("category".into())
                            }
                    })
                    .on_close(|s: &mut AppState| s.layanan.form_select_open = None)
                    .on_choose(|s: &mut AppState, id: &str, _| {
                        s.layanan.form_category = TextEdit::new(id);
                        s.layanan.form_select_open = None;
                    })
                    .build(k, &mut select_overlays),
            )
            .build(k);
        let unit_options = [
            ("lembar", "Lembar"),
            ("pcs", "Pcs"),
            ("jilid", "Jilid"),
            ("file", "File"),
        ]
        .into_iter()
        .map(|(id, label)| SelectOption::new(id, label));
        let unit = Field::new()
            .label("Satuan")
            .control(
                Select::options("layanan-unit", unit_options)
                    .label("Satuan")
                    .current(Some(&state.unit.text))
                    .open(state.form_select_open.as_deref() == Some("unit"))
                    .on_toggle(|s: &mut AppState| {
                        s.layanan.form_select_open =
                            if s.layanan.form_select_open.as_deref() == Some("unit") {
                                None
                            } else {
                                Some("unit".into())
                            }
                    })
                    .on_close(|s: &mut AppState| s.layanan.form_select_open = None)
                    .on_choose(|s: &mut AppState, id: &str, _| {
                        s.layanan.unit = TextEdit::new(id);
                        s.layanan.form_select_open = None;
                    })
                    .build(k, &mut select_overlays),
            )
            .build(k);
        let price = Field::new()
            .label("Harga dasar (Rp)")
            .control(
                TextInput::new(&state.price)
                    .label("Harga dasar (Rp)")
                    .width(None)
                    .on_edit(|s: &mut AppState| &mut s.layanan.price)
                    .build(k)
                    .key("layanan-price"),
            )
            .build(k);
        let mut body = col()
            .gap(12.0)
            .child(name)
            .child(category)
            .child(unit)
            .child(price)
            .child(
                Button::new(if state.active {
                    "Layanan aktif"
                } else {
                    "Layanan nonaktif"
                })
                .skin(secondary_button_skin(t, k))
                .on_press(|s: &mut AppState| s.layanan.active = !s.layanan.active)
                .build(k)
                .key("layanan-active"),
            );
        body = body
            .child(text("Tier harga grosir (opsional)").color(t.text_primary))
            .child(
                Button::new("Tambah tier")
                    .skin(secondary_button_skin(t, k))
                    .on_press(|s: &mut AppState| {
                        let last = s
                            .layanan
                            .tiers
                            .last()
                            .and_then(|v| parse_angka(&v.min.text))
                            .unwrap_or(0.0);
                        s.layanan.tiers.push(TierForm {
                            min: TextEdit::new(format!("{}", (last + 50.0).max(10.0))),
                            price: TextEdit::new(&s.layanan.price.text),
                        });
                    })
                    .build(k)
                    .key("layanan-tier-add"),
            );
        for (i, tier) in state.tiers.iter().enumerate() {
            body = body.child(
                row()
                    .gap(8.0)
                    .child(
                        col().grow(1.0).shrink().min_w(0.0).child(
                            TextInput::new(&tier.min)
                                .label("Minimal qty")
                                .width(None)
                                .on_edit(move |s: &mut AppState| &mut s.layanan.tiers[i].min)
                                .build(k)
                                .key(format!("layanan-tier-min-{i}")),
                        ),
                    )
                    .child(
                        col().grow(1.0).shrink().min_w(0.0).child(
                            TextInput::new(&tier.price)
                                .label("Harga tier")
                                .width(None)
                                .on_edit(move |s: &mut AppState| &mut s.layanan.tiers[i].price)
                                .build(k)
                                .key(format!("layanan-tier-price-{i}")),
                        ),
                    )
                    .child(
                        Button::new("Hapus tier")
                            .skin(secondary_button_skin(t, k))
                            .on_press(move |s: &mut AppState| {
                                s.layanan.tiers.remove(i);
                            })
                            .build(k),
                    ),
            );
        }
        body = body
            .child(text("Pemakaian stok per satuan (opsional)").color(t.text_primary))
            .child(
                Button::new("Tambah pemakaian stok")
                    .skin(secondary_button_skin(t, k))
                    .on_press(|s: &mut AppState, tx: &mut Tx| {
                        let first = s
                            .layanan
                            .stock
                            .iter()
                            .find(|v| !s.layanan.usage.iter().any(|u| u.stock_id == v.id))
                            .or_else(|| s.layanan.stock.first());
                        if let Some(item) = first {
                            s.layanan.usage.push(UsageForm {
                                stock_id: item.id.clone(),
                                qty: TextEdit::new("1"),
                            });
                        } else {
                            s.toasts.info(
                                "Belum ada item stok",
                                Some("Tambahkan barang di menu Stok terlebih dahulu.".into()),
                                tx,
                            );
                        }
                    })
                    .build(k)
                    .key("layanan-usage-add"),
            );
        for (i, usage) in state.usage.iter().enumerate() {
            let options: Vec<_> = state
                .stock
                .iter()
                .map(|v| SelectOption::new(v.id.clone(), format!("{} ({})", v.name, v.unit)))
                .collect();
            let select = Select::options(format!("layanan-usage-stock-{i}"), options)
                .label("Barang stok")
                .current(Some(&usage.stock_id))
                .open(state.usage_select_open == Some(i))
                .on_toggle(move |s: &mut AppState| {
                    s.layanan.usage_select_open = if s.layanan.usage_select_open == Some(i) {
                        None
                    } else {
                        Some(i)
                    }
                })
                .on_close(|s: &mut AppState| s.layanan.usage_select_open = None)
                .on_choose(move |s: &mut AppState, value: &str, _| {
                    s.layanan.usage[i].stock_id = value.to_string();
                    s.layanan.usage_select_open = None;
                })
                .build(k, &mut select_overlays);
            body = body.child(
                row()
                    .gap(8.0)
                    .child(col().grow(1.0).shrink().min_w(0.0).child(select))
                    .child(
                        col().w(110.0).child(
                            TextInput::new(&usage.qty)
                                .label("Qty per satuan")
                                .width(None)
                                .on_edit(move |s: &mut AppState| &mut s.layanan.usage[i].qty)
                                .build(k)
                                .key(format!("layanan-usage-qty-{i}")),
                        ),
                    )
                    .child(
                        Button::new("Hapus pemakaian")
                            .skin(secondary_button_skin(t, k))
                            .on_press(move |s: &mut AppState| {
                                s.layanan.usage.remove(i);
                                s.layanan.usage_select_open = None;
                            })
                            .build(k),
                    ),
            );
        }
        if let Some(err) = &state.form_error {
            body = body.child(text(err.clone()).color(t.text_primary));
        }
        let footer = row()
            .gap(8.0)
            .child(
                Button::new("Batal")
                    .skin(secondary_button_skin(t, k))
                    .disabled(state.saving)
                    .on_press(|s: &mut AppState| s.layanan.modal_open = false)
                    .build(k),
            )
            .child(
                Button::new("Simpan")
                    .skin(primary_button_skin(t, k))
                    .disabled(state.saving)
                    .on_press(|s: &mut AppState, tx: &mut Tx| save(s, tx))
                    .build(k)
                    .key("layanan-save"),
            );
        Modal::new(
            "layanan-form",
            if state.editing.is_some() {
                "Ubah layanan"
            } else {
                "Tambah layanan baru"
            },
        )
        .open(true)
        .close_disabled(state.saving)
        .body_scrollable(true)
        .child(body)
        .footer(footer)
        .on_close(|s: &mut AppState| s.layanan.modal_open = false)
        .build(k, overlays);
        overlays.extend(select_overlays);
    }
    col()
        .key("page-layanan")
        .w_full()
        .gap(20.0)
        .child(page_header(
            "Layanan",
            "Atur tarif dasar, tier harga grosir, dan pemakaian stok otomatis.",
            t,
        ))
        .child(
            section_card(t, k)
                .child(
                    text("Daftar layanan & tarif")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(t.text_primary),
                )
                .child(content),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app_with_temp_backend, pages::NavPage};
    use fotocopy_core::stock::StockItemInput;
    use rune::{Env, Runtime};
    use std::time::Duration;

    fn wait(rt: &mut Runtime<AppState>, condition: impl Fn(&AppState) -> bool) {
        for _ in 0..500 {
            rt.frame(0.016);
            if condition(&rt.state) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("timeout menunggu operasi layanan");
    }
    fn click(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("elemen {key} tidak ditemukan"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    #[test]
    fn headless_layanan_menyimpan_tier_stok_mengubah_dan_menghapus() {
        let dir = tempfile::tempdir().unwrap();
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Layanan).unwrap();
        let stock = backend
            .stock_save(StockItemInput {
                id: None,
                name: "Kertas uji".into(),
                unit: "lembar".into(),
                qty: 100.0,
                min_qty: 0.0,
                ..Default::default()
            })
            .unwrap();
        let mut rt = app.headless_runtime_with_on_ready((1400.0, 1200.0), Env::default());
        rt.frame(0.0);
        wait(&mut rt, |s| {
            !s.layanan.loading && !s.layanan.stock.is_empty()
        });
        rt.update(|s, tx| {
            open_form(s, None);
            save(s, tx);
        });
        assert_eq!(
            rt.state.layanan.form_error.as_deref(),
            Some("Isi nama layanan terlebih dahulu.")
        );
        rt.update(move |s, tx| {
            s.layanan.name = TextEdit::new("Cetak uji");
            s.layanan.tiers.push(TierForm {
                min: TextEdit::new("10"),
                price: TextEdit::new("700"),
            });
            s.layanan.usage.push(UsageForm {
                stock_id: stock.id,
                qty: TextEdit::new("0.5"),
            });
            save(s, tx);
        });
        wait(&mut rt, |s| {
            !s.layanan.saving
                && !s.layanan.modal_open
                && !s.layanan.loading
                && s.layanan.services.iter().any(|v| v.name == "Cetak uji")
        });
        let saved = backend
            .services_list(true)
            .unwrap()
            .into_iter()
            .find(|v| v.name == "Cetak uji")
            .unwrap();
        assert_eq!(saved.tiers[0].price, 700);
        assert_eq!(saved.stock_usage[0].qty_per_unit, 0.5);
        let id = saved.id.clone();
        let edited_id = id.clone();
        rt.update(move |s, tx| {
            open_form(s, Some(edited_id));
            s.layanan.name = TextEdit::new("Cetak baru");
            save(s, tx);
        });
        wait(&mut rt, |s| {
            !s.layanan.saving
                && !s.layanan.loading
                && s.layanan.services.iter().any(|v| v.name == "Cetak baru")
        });
        rt.update(move |s, _| s.layanan.delete_target = Some(id));
        rt.frame(0.016);
        click(&mut rt, "layanan-delete-confirm");
        wait(&mut rt, |s| {
            !s.layanan.action_busy && s.layanan.delete_target.is_none() && !s.layanan.loading
        });
        assert!(
            !backend
                .services_list(true)
                .unwrap()
                .iter()
                .any(|v| v.name == "Cetak baru")
        );
    }

    #[test]
    fn headless_filter_paginasi_dan_galat() {
        let dir = tempfile::tempdir().unwrap();
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Layanan).unwrap();
        for i in 0..25 {
            backend
                .service_save(ServiceInput {
                    id: None,
                    name: format!("Layanan uji {i:02}"),
                    category: "uji".into(),
                    unit: "lembar".into(),
                    price: i,
                    active: i % 2 == 0,
                    tiers: vec![],
                    stock_usage: vec![],
                })
                .unwrap();
        }
        let mut rt = app.headless_runtime_with_on_ready((1400.0, 1200.0), Env::default());
        rt.frame(0.0);
        wait(&mut rt, |s| {
            !s.layanan.loading && s.layanan.services.len() >= 25
        });
        rt.update(|s, _| {
            s.layanan.category = "uji".into();
            s.layanan.page = 2;
        });
        assert_eq!(rt.state.layanan.filtered().len(), 25);
        assert_eq!(rt.state.layanan.visible().len(), 5);
        rt.frame(0.016);
        click(&mut rt, "price");
        let prices: Vec<_> = rt
            .state
            .layanan
            .filtered()
            .iter()
            .map(|v| v.price)
            .collect();
        assert!(prices.windows(2).all(|w| w[0] <= w[1]) || prices.windows(2).all(|w| w[0] >= w[1]));
        assert_eq!(rt.state.layanan.page, 1);
        rt.update(|s, _| {
            s.layanan.active_only = true;
            s.layanan.search = TextEdit::new("uji 02");
        });
        assert_eq!(rt.state.layanan.filtered().len(), 1);
        rt.update(|s, _| {
            s.layanan.search = TextEdit::new("tidak ada");
        });
        rt.frame(0.016);
        assert!(rt.find("layanan-empty").is_some());
        {
            let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
            conn.execute("ALTER TABLE services RENAME TO services_bak", [])
                .unwrap();
        }
        rt.update(|s, _| on_enter(s));
        wait(&mut rt, |s| !s.layanan.loading && s.layanan.error.is_some());
        assert!(rt.find("layanan-error").is_some());
    }
}
