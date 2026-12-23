//! Halaman persediaan bahan.
use crate::format::{
    StockMovementType, format_angka, format_date_short, format_date_time, format_qty,
    movement_type_label, parse_angka, to_local_date_iso,
};
use crate::pages::{body_style, page_header, section_card};
use crate::theme::ThemeTokens;
use crate::widgets::{
    ConfirmDialog, EmptyState, ErrorBanner, ErrorBannerVariant, Modal, Pager, PagerMetrics,
    danger_outline_button_skin, filter_button_skin, primary_button_skin,
    secondary_button_skin,
};
use crate::{AppState, app_ctx, backend::UiError, icons, impor_ui};
use fotocopy_core::modal::{BatchCostInput, StockBatch};
use fotocopy_core::stock::{MoveInput, StockItem, StockItemInput, StockMovement};
use rune::{Cx, El, KeyEvent, TextEdit, Tx, col, el, row, text};
use rune_kit::{
    Button, Callout, Cell, ControlSize, Field, Kit, SegmentedControl, SortDir, Table, TableColumn,
    TableState, TableStyle, TextInput,
};

const STOCK_PAGE_SIZE: usize = 20;
const MOVEMENTS_PAGE_SIZE: usize = 10;
const MOVEMENTS_FETCH_LIMIT: i64 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemInvalidField {
    Name,
    Unit,
    Qty,
    TotalCost,
    MinQty,
}

/// Satu kali barang masuk beserta isian harga modalnya.
pub struct BatchForm {
    pub batch: StockBatch,
    pub cost: TextEdit,
    pub initial: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MoveKind {
    #[default]
    In,
    Out,
    Adjust,
}

impl MoveKind {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
            Self::Adjust => "adjust",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::In => 0,
            Self::Out => 1,
            Self::Adjust => 2,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Out,
            2 => Self::Adjust,
            _ => Self::In,
        }
    }
}

#[derive(Default)]
pub struct StokState {
    pub items: Vec<StockItem>,
    pub loading: bool,
    pub error: Option<UiError>,
    pub page: usize,
    pub search: TextEdit,
    pub filter: u8,
    pub sort: Option<(String, SortDir)>,
    pub table: TableState,
    pub active_item_id: Option<String>,

    // Modal tambah / ubah bahan
    pub item_modal_open: bool,
    pub editing_id: Option<String>,
    pub item_name: TextEdit,
    pub item_unit: TextEdit,
    pub item_qty: TextEdit,
    pub item_min_qty: TextEdit,
    pub item_total_cost: TextEdit,
    pub item_batches: Vec<BatchForm>,
    pub item_batches_loading: bool,
    pub item_batches_error: Option<UiError>,
    pub item_initial_snapshot: (String, String, String, String),
    pub item_form_error: Option<String>,
    pub item_invalid_field: Option<ItemInvalidField>,
    pub item_saving: bool,

    // Modal mutasi stok
    pub move_modal_open: bool,
    pub move_target: Option<StockItem>,
    pub move_type: MoveKind,
    pub move_qty: TextEdit,
    pub move_total_cost: TextEdit,
    pub move_note: TextEdit,
    pub move_initial_snapshot: (MoveKind, String, String),
    pub move_error: Option<String>,
    pub move_invalid_qty: bool,
    pub move_invalid_cost: bool,
    pub move_saving: bool,

    // Modal riwayat mutasi per bahan
    pub history_modal_open: bool,
    pub history_target: Option<StockItem>,
    pub history_movements: Vec<StockMovement>,
    pub history_loading: bool,
    pub history_error: Option<UiError>,
    pub history_page: usize,
    pub history_table: TableState,

    // Dialog konfirmasi hapus stok
    pub delete_target: Option<StockItem>,
    pub delete_busy: bool,
}

impl StokState {
    fn is_item_dirty(&self) -> bool {
        self.item_modal_open
            && (
                self.item_name.text.as_str(),
                self.item_unit.text.as_str(),
                self.item_qty.text.as_str(),
                self.item_min_qty.text.as_str(),
            ) != (
                self.item_initial_snapshot.0.as_str(),
                self.item_initial_snapshot.1.as_str(),
                self.item_initial_snapshot.2.as_str(),
                self.item_initial_snapshot.3.as_str(),
            )
            || self.item_modal_open
                && (!self.item_total_cost.text.is_empty()
                    || self.item_batches.iter().any(|b| b.cost.text != b.initial))
    }

    fn is_move_dirty(&self) -> bool {
        self.move_modal_open
            && (
                self.move_type,
                self.move_qty.text.as_str(),
                self.move_note.text.as_str(),
            ) != (
                self.move_initial_snapshot.0,
                self.move_initial_snapshot.1.as_str(),
                self.move_initial_snapshot.2.as_str(),
            )
            || self.move_modal_open && !self.move_total_cost.text.is_empty()
    }
}

fn format_plain_number(value: f64) -> String {
    format_angka(value, 4)
}

/// "Rp 100" atau "Rp 94,5" untuk harga per satuan.
fn format_modal(value: f64) -> String {
    format!("Rp {}", format_qty(Some(value), 2))
}

/// Total harga beli dari kolom isian: `Ok(None)` bila dikosongkan.
fn baca_total(input: &TextEdit) -> Result<Option<i64>, String> {
    if input.text.trim().is_empty() {
        return Ok(None);
    }
    match parse_angka(&input.text) {
        Some(v) if (0.0..=9e15).contains(&v) => Ok(Some(v.round() as i64)),
        _ => Err("Isi total harga beli dengan angka 0 atau lebih.".to_string()),
    }
}

pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

pub fn on_enter(s: &mut AppState) {
    load(s);
}

fn load(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.stok.loading = true;
    s.stok.error = None;
    if !app_ctx::run_job(
        s,
        "stok.list",
        |b| b.stock_list(),
        |s, _, result| {
            s.stok.loading = false;
            match result {
                Ok(items) => s.stok.items = items,
                Err(err) => s.stok.error = Some(err),
            }
            true
        },
    ) {
        s.stok.loading = false;
    }
}

fn filtered(s: &StokState) -> Vec<&StockItem> {
    let query = s.search.text.trim().to_lowercase();
    let mut items: Vec<_> = s
        .items
        .iter()
        .filter(|i| {
            (s.filter == 0
                || (s.filter == 1 && i.is_low)
                || (s.filter == 2 && i.qty <= 0.0)
                || (s.filter == 3 && i.cost_missing))
                && (i.name.to_lowercase().contains(&query)
                    || i.unit.to_lowercase().contains(&query))
        })
        .collect();
    items.sort_by(|a, b| {
        if let Some((field, dir)) = &s.sort {
            dir.apply(match field.as_str() {
                "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                "unit" => a.unit.to_lowercase().cmp(&b.unit.to_lowercase()),
                "qty" => a.qty.total_cmp(&b.qty),
                "min" => a.min_qty.total_cmp(&b.min_qty),
                "cost" => urutan_modal(a).total_cmp(&urutan_modal(b)),
                _ => a.is_low.cmp(&b.is_low),
            })
        } else {
            b.is_low
                .cmp(&a.is_low)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }
    });
    items
}

/// Barang yang modalnya belum diisi berkumpul di awal urutan naik.
fn urutan_modal(i: &StockItem) -> f64 {
    if i.cost_missing {
        -1.0
    } else {
        i.unit_cost.unwrap_or(0.0)
    }
}

fn paged(s: &StokState) -> Vec<&StockItem> {
    let items = filtered(s);
    let m = PagerMetrics::compute(s.page, items.len(), STOCK_PAGE_SIZE);
    m.slice(&items).to_vec()
}

pub fn open_create_item(s: &mut AppState) {
    s.stok.active_item_id = None;
    s.stok.editing_id = None;
    s.stok.item_name = TextEdit::new("");
    s.stok.item_unit = TextEdit::new("lembar");
    s.stok.item_qty = TextEdit::new("0");
    s.stok.item_min_qty = TextEdit::new("50");
    s.stok.item_initial_snapshot = (
        String::new(),
        "lembar".to_string(),
        "0".to_string(),
        "50".to_string(),
    );
    s.stok.item_form_error = None;
    s.stok.item_invalid_field = None;
    s.stok.item_saving = false;
    s.stok.item_total_cost = TextEdit::new("");
    s.stok.item_batches.clear();
    s.stok.item_batches_loading = false;
    s.stok.item_batches_error = None;
    s.stok.item_modal_open = true;
}

pub fn open_edit_item(s: &mut AppState, item: &StockItem) {
    s.stok.active_item_id = Some(item.id.clone());
    s.stok.editing_id = Some(item.id.clone());
    let qty_s = format_plain_number(item.qty);
    let min_s = format_plain_number(item.min_qty);
    s.stok.item_name = TextEdit::new(&item.name);
    s.stok.item_unit = TextEdit::new(&item.unit);
    s.stok.item_qty = TextEdit::new(&qty_s);
    s.stok.item_min_qty = TextEdit::new(&min_s);
    s.stok.item_initial_snapshot = (item.name.clone(), item.unit.clone(), qty_s, min_s);
    s.stok.item_form_error = None;
    s.stok.item_invalid_field = None;
    s.stok.item_saving = false;
    s.stok.item_total_cost = TextEdit::new("");
    s.stok.item_batches.clear();
    s.stok.item_batches_loading = false;
    s.stok.item_batches_error = None;
    s.stok.item_modal_open = true;
    load_batches(s);
}

fn load_batches(s: &mut AppState) {
    let Some(id) = s.stok.editing_id.clone() else {
        return;
    };
    s.stok.item_batches_loading = true;
    s.stok.item_batches_error = None;
    if !app_ctx::run_job(
        s,
        "stok.batches",
        move |b| b.stock_batches(&id),
        |s, _, res| {
            s.stok.item_batches_loading = false;
            match res {
                Ok(list) => {
                    s.stok.item_batches = list
                        .into_iter()
                        .map(|batch| {
                            let initial =
                                batch.unit_cost.map(format_plain_number).unwrap_or_default();
                            BatchForm {
                                cost: TextEdit::new(&initial),
                                initial,
                                batch,
                            }
                        })
                        .collect();
                }
                Err(err) => s.stok.item_batches_error = Some(err),
            }
            true
        },
    ) {
        s.stok.item_batches_loading = false;
    }
}

pub fn save_item(s: &mut AppState, tx: &mut Tx) {
    if s.stok.item_saving {
        return;
    }
    s.stok.item_form_error = None;
    s.stok.item_invalid_field = None;

    let name = s.stok.item_name.text.trim().to_string();
    if name.is_empty() {
        s.stok.item_form_error = Some("Isi nama barang terlebih dahulu.".to_string());
        s.stok.item_invalid_field = Some(ItemInvalidField::Name);
        tx.focus("stok-item-name", true);
        return;
    }

    let unit = s.stok.item_unit.text.trim().to_string();
    if unit.is_empty() {
        s.stok.item_form_error = Some("Isi satuan barang terlebih dahulu.".to_string());
        s.stok.item_invalid_field = Some(ItemInvalidField::Unit);
        tx.focus("stok-item-unit", true);
        return;
    }

    let is_edit = s.stok.editing_id.is_some();
    let qty = if is_edit {
        parse_angka(&s.stok.item_qty.text).unwrap_or(0.0)
    } else {
        match parse_angka(&s.stok.item_qty.text) {
            Some(v) if v >= 0.0 => v,
            _ => {
                s.stok.item_form_error = Some("Jumlah stok awal harus 0 atau lebih.".to_string());
                s.stok.item_invalid_field = Some(ItemInvalidField::Qty);
                tx.focus("stok-item-qty", true);
                return;
            }
        }
    };

    let min_qty = match parse_angka(&s.stok.item_min_qty.text) {
        Some(v) if v >= 0.0 => v,
        _ => {
            s.stok.item_form_error = Some("Batas minimum harus 0 atau lebih.".to_string());
            s.stok.item_invalid_field = Some(ItemInvalidField::MinQty);
            tx.focus("stok-item-min-qty", true);
            return;
        }
    };

    let total_cost = match baca_total(&s.stok.item_total_cost) {
        Ok(Some(_)) if qty <= 0.0 => {
            Err("Isi stok awal dulu supaya modal per satuannya bisa dihitung.".to_string())
        }
        hasil => hasil,
    };
    let total_cost = match total_cost {
        Ok(v) => v,
        Err(pesan) => {
            s.stok.item_form_error = Some(pesan);
            s.stok.item_invalid_field = Some(ItemInvalidField::TotalCost);
            tx.focus("stok-item-total-cost", true);
            return;
        }
    };
    let mut batch_costs = Vec::new();
    for (i, b) in s.stok.item_batches.iter().enumerate() {
        if b.cost.text.trim() == b.initial {
            continue;
        }
        match parse_angka(&b.cost.text) {
            Some(unit_cost) if unit_cost >= 0.0 => batch_costs.push(BatchCostInput {
                id: b.batch.id.clone(),
                unit_cost,
            }),
            _ => {
                s.stok.item_form_error =
                    Some("Isi modal per satuan dengan angka 0 atau lebih.".to_string());
                tx.focus(format!("stok-item-batch-{i}"), true);
                return;
            }
        }
    }

    s.stok.item_saving = true;
    let input = StockItemInput {
        id: s.stok.editing_id.clone(),
        name,
        unit,
        qty,
        min_qty,
        total_cost,
        batch_costs,
    };

    let started = app_ctx::run_job(
        s,
        "stok.save",
        move |b| b.stock_save(input),
        move |s, tx, res| {
            s.stok.item_saving = false;
            match res {
                Ok(saved) => {
                    s.toasts.success(
                        if is_edit {
                            "Item stok diperbarui"
                        } else {
                            "Item stok ditambahkan"
                        },
                        Some(saved.name),
                        tx,
                    );
                    s.stok.item_modal_open = false;
                    load(s);
                }
                Err(err) => {
                    s.stok.item_form_error = Some(err.message.clone());
                    app_ctx::toast_error(s, tx, "Gagal menyimpan item stok", &err);
                }
            }
            true
        },
    );
    if !started {
        s.stok.item_saving = false;
    }
}

/// Isian total harga beli dengan modal per satuan yang langsung dihitung.
fn total_cost_field(
    input: TextInput,
    key: &'static str,
    total: &TextEdit,
    qty: &TextEdit,
    unit: &str,
    t: &ThemeTokens,
    k: &Kit,
) -> El {
    let label = "Total harga beli (opsional)";
    let unit = if unit.is_empty() { "satuan" } else { unit };
    let hint = match (baca_total(total), parse_angka(&qty.text)) {
        (Ok(Some(total)), Some(qty)) if qty > 0.0 => {
            format!("Modal {} per {unit}.", format_modal(total as f64 / qty))
        }
        _ => "Harga untuk semua barang yang masuk ini. Dipakai untuk menghitung laba.".to_string(),
    };
    col()
        .w_full()
        .gap(6.0)
        .child(
            Field::new()
                .label(label)
                .control(
                    input
                        .label(label)
                        .placeholder("Contoh: 50000")
                        .width(None)
                        .build(k)
                        .key(key),
                )
                .build(k),
        )
        .child(
            text(hint)
                .key(format!("{key}-hint"))
                .font(body_style(12.0, 500.0))
                .color(t.text_secondary)
                .wrap(),
        )
}

fn batches_section(state: &StokState, saving: bool, t: &ThemeTokens, k: &Kit) -> El {
    let unit = state.item_unit.text.trim();
    let unit = if unit.is_empty() { "satuan" } else { unit };
    let mut section = col().key("stok-item-batches").w_full().gap(8.0).child(
        text(format!("Modal per {unit}"))
            .font(body_style(13.0, 600.0))
            .color(t.text_primary),
    );
    if state.item_batches_loading {
        return section.child(
            text("Memuat harga modal…")
                .font(body_style(13.0, 400.0))
                .color(t.text_muted),
        );
    }
    if let Some(err) = &state.item_batches_error {
        return section.child(
            app_ctx::error_banner("stok-batches-error", "Gagal memuat harga modal", err)
                .on_retry(|s: &mut AppState| load_batches(s))
                .build(t, k),
        );
    }
    if state.item_batches.is_empty() {
        return section.child(
            text("Stok sedang kosong. Modal diisi saat barang masuk lewat tombol Mutasi.")
                .font(body_style(13.0, 400.0))
                .color(t.text_muted)
                .wrap(),
        );
    }
    section = section.child(
        text("Stok lama tetap memakai modalnya sendiri dan dihitung terjual lebih dulu.")
            .font(body_style(13.0, 400.0))
            .color(t.text_muted)
            .wrap(),
    );
    for (i, form) in state.item_batches.iter().enumerate() {
        let tanggal = format_date_short(&to_local_date_iso(&form.batch.received_at));
        let sisa = if form.batch.qty_left > 0.0 {
            format!("Sisa {} {unit}", format_qty(Some(form.batch.qty_left), 3))
        } else {
            "Sudah habis".to_string()
        };
        section = section.child(
            row()
                .key(format!("stok-item-batch-row-{i}"))
                .w_full()
                .gap(12.0)
                .items_center()
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(format!("Masuk {tanggal}"))
                                .font(body_style(13.0, 600.0))
                                .color(t.text_primary),
                        )
                        .child(
                            text(sisa)
                                .font(body_style(12.0, 400.0))
                                .color(t.text_secondary),
                        ),
                )
                .child(
                    TextInput::new(&form.cost)
                        .label(format!("Modal per {unit}, masuk {tanggal}"))
                        .placeholder("Belum diisi")
                        .width(Some(160.0))
                        .disabled(saving)
                        .on_edit(move |s: &mut AppState| &mut s.stok.item_batches[i].cost)
                        .on_change(|s: &mut AppState, _| s.stok.item_form_error = None)
                        .on_submit(|s: &mut AppState, tx: &mut Tx| save_item(s, tx))
                        .build(k)
                        .key(format!("stok-item-batch-{i}")),
                ),
        );
    }
    section
}

fn render_item_modal(s: &AppState, t: &ThemeTokens, k: &Kit, overlays: &mut Vec<El>) {
    let state = &s.stok;
    let is_edit = state.editing_id.is_some();
    let saving = state.item_saving;
    let title = if is_edit {
        "Ubah item stok"
    } else {
        "Tambah item stok"
    };

    let name_field = Field::new()
        .label("Nama barang")
        .control(
            TextInput::new(&state.item_name)
                .label("Nama barang")
                .placeholder("Contoh: Kertas HVS A4 70gr")
                .width(None)
                .invalid(state.item_invalid_field == Some(ItemInvalidField::Name))
                .disabled(saving)
                .on_edit(|s: &mut AppState| &mut s.stok.item_name)
                .on_change(|s: &mut AppState, _| {
                    if s.stok.item_invalid_field == Some(ItemInvalidField::Name) {
                        s.stok.item_invalid_field = None;
                    }
                    s.stok.item_form_error = None;
                })
                .on_submit(|s: &mut AppState, tx: &mut Tx| save_item(s, tx))
                .build(k)
                .key("stok-item-name"),
        )
        .build(k);

    let unit_field = Field::new()
        .label("Satuan")
        .control(
            TextInput::new(&state.item_unit)
                .label("Satuan")
                .placeholder("Contoh: lembar, botol, pcs, roll")
                .width(None)
                .invalid(state.item_invalid_field == Some(ItemInvalidField::Unit))
                .disabled(saving)
                .on_edit(|s: &mut AppState| &mut s.stok.item_unit)
                .on_change(|s: &mut AppState, _| {
                    if s.stok.item_invalid_field == Some(ItemInvalidField::Unit) {
                        s.stok.item_invalid_field = None;
                    }
                    s.stok.item_form_error = None;
                })
                .on_submit(|s: &mut AppState, tx: &mut Tx| save_item(s, tx))
                .build(k)
                .key("stok-item-unit"),
        )
        .build(k);

    let qty_label = if is_edit {
        "Stok saat ini"
    } else {
        "Stok awal"
    };
    let qty_field = Field::new()
        .label(qty_label)
        .control(
            TextInput::new(&state.item_qty)
                .label(qty_label)
                .placeholder("0")
                .width(None)
                .invalid(state.item_invalid_field == Some(ItemInvalidField::Qty))
                .disabled(is_edit || saving)
                .on_edit(|s: &mut AppState| &mut s.stok.item_qty)
                .on_change(|s: &mut AppState, _| {
                    if s.stok.item_invalid_field == Some(ItemInvalidField::Qty) {
                        s.stok.item_invalid_field = None;
                    }
                    s.stok.item_form_error = None;
                })
                .on_submit(|s: &mut AppState, tx: &mut Tx| save_item(s, tx))
                .build(k)
                .key("stok-item-qty"),
        )
        .build(k);

    let min_qty_field = Field::new()
        .label("Batas minimum")
        .control(
            TextInput::new(&state.item_min_qty)
                .label("Batas minimum")
                .placeholder("50")
                .width(None)
                .invalid(state.item_invalid_field == Some(ItemInvalidField::MinQty))
                .disabled(saving)
                .on_edit(|s: &mut AppState| &mut s.stok.item_min_qty)
                .on_change(|s: &mut AppState, _| {
                    if s.stok.item_invalid_field == Some(ItemInvalidField::MinQty) {
                        s.stok.item_invalid_field = None;
                    }
                    s.stok.item_form_error = None;
                })
                .on_submit(|s: &mut AppState, tx: &mut Tx| save_item(s, tx))
                .build(k)
                .key("stok-item-min-qty"),
        )
        .build(k);

    let mut body = col()
        .w_full()
        .gap(14.0)
        .child(name_field)
        .child(unit_field)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(col().grow(1.0).min_w(0.0).child(qty_field))
                .child(col().grow(1.0).min_w(0.0).child(min_qty_field)),
        );

    if is_edit {
        body = body.child(batches_section(state, saving, t, k));
    } else {
        body = body.child(total_cost_field(
            TextInput::new(&state.item_total_cost)
                .invalid(state.item_invalid_field == Some(ItemInvalidField::TotalCost))
                .disabled(saving)
                .on_edit(|s: &mut AppState| &mut s.stok.item_total_cost)
                .on_change(|s: &mut AppState, _| {
                    if s.stok.item_invalid_field == Some(ItemInvalidField::TotalCost) {
                        s.stok.item_invalid_field = None;
                    }
                    s.stok.item_form_error = None;
                })
                .on_submit(|s: &mut AppState, tx: &mut Tx| save_item(s, tx)),
            "stok-item-total-cost",
            &state.item_total_cost,
            &state.item_qty,
            state.item_unit.text.trim(),
            t,
            k,
        ));
    }

    if is_edit {
        body = body.child(
            el().w_full()
                .px(12.0)
                .py(10.0)
                .radius(6.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(
                    text(
                        "Perubahan jumlah stok item yang sudah ada dilakukan lewat tombol Mutasi.",
                    )
                    .font(body_style(12.0, 500.0))
                    .color(t.text_secondary)
                    .wrap(),
                ),
        );
    }

    if let Some(err_msg) = &state.item_form_error {
        body = body.child(
            ErrorBanner::new(err_msg)
                .key("stok-item-form-error")
                .build(t, k),
        );
    }

    let footer = row()
        .gap(8.0)
        .items_center()
        .child(
            Button::new("Batal")
                .skin(secondary_button_skin(t, k))
                .disabled(saving)
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    if !s.stok.item_saving {
                        s.stok.item_modal_open = false;
                    }
                })
                .build(k)
                .key("stok-item-cancel-btn"),
        )
        .child(
            Button::new(if saving { "Menyimpan…" } else { "Simpan" })
                .skin(primary_button_skin(t, k))
                .disabled(saving)
                .on_press(|s: &mut AppState, tx: &mut Tx| save_item(s, tx))
                .build(k)
                .key("stok-item-save-btn"),
        );

    Modal::new("stok-item-modal", title)
        .open(state.item_modal_open)
        .width(620.0)
        .body_scrollable(true)
        .close_disabled(saving)
        .close_on_backdrop(!saving && !state.is_item_dirty())
        .on_close(|s: &mut AppState| {
            if !s.stok.item_saving {
                s.stok.item_modal_open = false;
            }
        })
        .child(body)
        .footer(footer)
        .build(k, overlays);
}

pub fn open_move(s: &mut AppState, item: &StockItem) {
    open_move_with_type(s, item, MoveKind::In);
}

pub fn open_move_with_type(s: &mut AppState, item: &StockItem, kind: MoveKind) {
    let qty_s = if kind == MoveKind::Adjust {
        format_plain_number(item.qty)
    } else {
        "1".to_string()
    };
    s.stok.active_item_id = Some(item.id.clone());
    s.stok.move_target = Some(item.clone());
    s.stok.move_type = kind;
    s.stok.move_qty = TextEdit::new(&qty_s);
    s.stok.move_note = TextEdit::new("");
    s.stok.move_initial_snapshot = (kind, qty_s, String::new());
    s.stok.move_error = None;
    s.stok.move_invalid_qty = false;
    s.stok.move_invalid_cost = false;
    s.stok.move_total_cost = TextEdit::new("");
    s.stok.move_saving = false;
    s.stok.move_modal_open = true;
}

pub fn set_move_type(s: &mut AppState, next_type: MoveKind) {
    s.stok.move_type = next_type;
    let qty_s = if next_type == MoveKind::Adjust {
        s.stok
            .move_target
            .as_ref()
            .map(|t| format_plain_number(t.qty))
            .unwrap_or_else(|| "0".to_string())
    } else {
        "1".to_string()
    };
    s.stok.move_qty = TextEdit::new(&qty_s);
    s.stok.move_error = None;
    s.stok.move_invalid_qty = false;
    s.stok.move_invalid_cost = false;
}

pub fn submit_move(s: &mut AppState, tx: &mut Tx) {
    let Some(target) = s.stok.move_target.clone() else {
        return;
    };
    if s.stok.move_saving {
        return;
    }
    s.stok.move_error = None;
    s.stok.move_invalid_qty = false;

    let Some(qty) = parse_angka(&s.stok.move_qty.text) else {
        s.stok.move_error = Some("Isi jumlah pergerakan stok yang valid.".to_string());
        s.stok.move_invalid_qty = true;
        tx.focus("stok-move-qty", true);
        return;
    };
    if s.stok.move_type != MoveKind::Adjust && qty <= 0.0 {
        s.stok.move_error = Some("Isi jumlah lebih dari 0.".to_string());
        s.stok.move_invalid_qty = true;
        tx.focus("stok-move-qty", true);
        return;
    }
    if s.stok.move_type == MoveKind::Adjust && qty < 0.0 {
        s.stok.move_error = Some("Isi stok fisik aktual 0 atau lebih.".to_string());
        s.stok.move_invalid_qty = true;
        tx.focus("stok-move-qty", true);
        return;
    }

    let total_cost = if s.stok.move_type == MoveKind::In {
        match baca_total(&s.stok.move_total_cost) {
            Ok(v) => v,
            Err(pesan) => {
                s.stok.move_error = Some(pesan);
                s.stok.move_invalid_cost = true;
                tx.focus("stok-move-total-cost", true);
                return;
            }
        }
    } else {
        None
    };

    let note_trimmed = s.stok.move_note.text.trim().to_string();
    let note = if note_trimmed.is_empty() {
        None
    } else {
        Some(note_trimmed)
    };
    let input = MoveInput {
        stock_item_id: target.id,
        r#type: s.stok.move_type.as_api_str().to_string(),
        qty,
        note,
        total_cost,
    };

    s.stok.move_saving = true;
    let started = app_ctx::run_job(
        s,
        "stok.move",
        move |b| b.stock_move(input),
        |s, tx, res| {
            s.stok.move_saving = false;
            match res {
                Ok(updated) => {
                    s.toasts.success(
                        format!("Stok \"{}\" diperbarui", updated.name),
                        Some(format!(
                            "Stok saat ini: {} {}",
                            format_qty(Some(updated.qty), 3),
                            updated.unit
                        )),
                        tx,
                    );
                    s.stok.move_modal_open = false;
                    load(s);
                }
                Err(err) => {
                    s.stok.move_error = Some(err.message.clone());
                    app_ctx::toast_error(s, tx, "Gagal memindahkan stok", &err);
                }
            }
            true
        },
    );
    if !started {
        s.stok.move_saving = false;
    }
}

fn render_move_modal(s: &AppState, t: &ThemeTokens, k: &Kit, overlays: &mut Vec<El>) {
    let state = &s.stok;
    let saving = state.move_saving;
    let title = match &state.move_target {
        Some(target) => format!("Pergerakan stok: {}", target.name),
        None => "Pergerakan stok".to_string(),
    };

    let mut body = col().w_full().gap(14.0);
    if let Some(target) = &state.move_target {
        let current_row = row()
            .w_full()
            .justify_between()
            .items_center()
            .px(12.0)
            .py(10.0)
            .radius(6.0)
            .fill(t.bg_subtle)
            .border(1.0, t.border)
            .child(
                text("Stok saat ini")
                    .font(body_style(13.0, 500.0))
                    .color(t.text_secondary),
            )
            .child(
                text(format!("{} {}", format_qty(Some(target.qty), 3), target.unit))
                    .font(body_style(13.0, 600.0))
                    .color(t.text_primary),
            );

        let type_control = Field::new()
            .label("Jenis pergerakan")
            .control(
                SegmentedControl::new(
                    &["Barang masuk (+)", "Barang keluar (-)", "Koreksi fisik (=)"],
                    Some(state.move_type.index()),
                )
                .key("stok-move-type")
                .segment_key(0, "stok-move-type-in")
                .segment_key(1, "stok-move-type-out")
                .segment_key(2, "stok-move-type-adjust")
                .label("Jenis pergerakan")
                .aria_disabled(saving)
                .fit()
                .on_pick(|s: &mut AppState, idx, _| {
                    if !s.stok.move_saving {
                        set_move_type(s, MoveKind::from_index(idx));
                    }
                })
                .build(k),
            )
            .build(k);

        let qty_label = match state.move_type {
            MoveKind::In => format!("Jumlah masuk ({})", target.unit),
            MoveKind::Out => format!("Jumlah keluar ({})", target.unit),
            MoveKind::Adjust => format!("Jumlah stok fisik aktual ({})", target.unit),
        };
        let qty_field = Field::new()
            .label(qty_label.clone())
            .control(
                TextInput::new(&state.move_qty)
                    .label(qty_label)
                    .placeholder("0")
                    .width(None)
                    .invalid(state.move_invalid_qty)
                    .disabled(saving)
                    .on_edit(|s: &mut AppState| &mut s.stok.move_qty)
                    .on_change(|s: &mut AppState, _| {
                        s.stok.move_invalid_qty = false;
                        s.stok.move_error = None;
                    })
                    .on_submit(|s: &mut AppState, tx: &mut Tx| submit_move(s, tx))
                    .build(k)
                    .key("stok-move-qty"),
            )
            .build(k);

        body = body.child(current_row).child(type_control).child(qty_field);
        if state.move_type == MoveKind::In {
            body = body.child(total_cost_field(
                TextInput::new(&state.move_total_cost)
                    .invalid(state.move_invalid_cost)
                    .disabled(saving)
                    .on_edit(|s: &mut AppState| &mut s.stok.move_total_cost)
                    .on_change(|s: &mut AppState, _| {
                        s.stok.move_invalid_cost = false;
                        s.stok.move_error = None;
                    })
                    .on_submit(|s: &mut AppState, tx: &mut Tx| submit_move(s, tx)),
                "stok-move-total-cost",
                &state.move_total_cost,
                &state.move_qty,
                &target.unit,
                t,
                k,
            ));
        }

        if let Some(q) = parse_angka(&state.move_qty.text) {
            let preview_qty = match state.move_type {
                MoveKind::In => target.qty + q,
                MoveKind::Out => target.qty - q,
                MoveKind::Adjust => q,
            };
            let preview_color = if preview_qty < 0.0 {
                t.danger
            } else {
                t.text_primary
            };
            let mut preview_row = row()
                .gap(6.0)
                .items_center()
                .child(
                    text("Stok setelah simpan:")
                        .font(body_style(13.0, 500.0))
                        .color(t.text_secondary),
                )
                .child(
                    text(format!(
                        "{} {}",
                        format_qty(Some(preview_qty), 3),
                        target.unit
                    ))
                    .font(body_style(13.0, 600.0))
                    .color(preview_color),
                );
            if state.move_type == MoveKind::Adjust {
                let delta = ((preview_qty - target.qty) * 10000.0).round() / 10000.0;
                let delta_str = if delta > 0.0 {
                    format!("+{}", format_qty(Some(delta), 3))
                } else {
                    format_qty(Some(delta), 3)
                };
                preview_row = preview_row.child(
                    text(format!("(selisih: {delta_str} {})", target.unit))
                        .font(body_style(13.0, 400.0))
                        .color(t.text_muted),
                );
            }
            body = body.child(preview_row);
        }

        let note_placeholder = if state.move_type == MoveKind::In {
            "Contoh: Beli 2 dus kertas dari supplier"
        } else {
            "Contoh: Hasil hitung ulang rak"
        };
        let note_field = Field::new()
            .label("Catatan (opsional)")
            .control(
                TextInput::new(&state.move_note)
                    .label("Catatan")
                    .placeholder(note_placeholder)
                    .width(None)
                    .disabled(saving)
                    .on_edit(|s: &mut AppState| &mut s.stok.move_note)
                    .on_submit(|s: &mut AppState, tx: &mut Tx| submit_move(s, tx))
                    .build(k)
                    .key("stok-move-note"),
            )
            .build(k);
        body = body.child(note_field);

        if let Some(err_msg) = &state.move_error {
            body = body.child(
                ErrorBanner::new(err_msg)
                    .key("stok-move-form-error")
                    .build(t, k),
            );
        }
    }

    let footer = row()
        .gap(8.0)
        .items_center()
        .child(
            Button::new("Batal")
                .skin(secondary_button_skin(t, k))
                .disabled(saving)
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    if !s.stok.move_saving {
                        s.stok.move_modal_open = false;
                    }
                })
                .build(k)
                .key("stok-move-cancel-btn"),
        )
        .child(
            Button::new(if saving {
                "Menyimpan…"
            } else {
                "Simpan pergerakan"
            })
            .skin(primary_button_skin(t, k))
            .disabled(saving)
            .on_press(|s: &mut AppState, tx: &mut Tx| submit_move(s, tx))
            .build(k)
            .key("stok-move-save-btn"),
        );

    Modal::new("stok-move-modal", title)
        .open(state.move_modal_open)
        .width(620.0)
        .body_scrollable(true)
        .close_disabled(saving)
        .close_on_backdrop(!saving && !state.is_move_dirty())
        .on_close(|s: &mut AppState| {
            if !s.stok.move_saving {
                s.stok.move_modal_open = false;
            }
        })
        .child(body)
        .footer(footer)
        .build(k, overlays);
}

fn history_paged(s: &StokState) -> Vec<&StockMovement> {
    let m = PagerMetrics::compute(s.history_page, s.history_movements.len(), MOVEMENTS_PAGE_SIZE);
    m.slice(&s.history_movements).iter().collect()
}

pub fn load_history(s: &mut AppState) {
    let Some(target) = s.stok.history_target.clone() else {
        return;
    };
    if s.backend.is_none() {
        return;
    }
    s.stok.history_loading = true;
    s.stok.history_error = None;
    let item_id = target.id;
    let started = app_ctx::run_job(
        s,
        "stok.movements",
        move |b| b.stock_movements_list(Some(item_id), Some(MOVEMENTS_FETCH_LIMIT)),
        |s, tx, res| {
            s.stok.history_loading = false;
            match res {
                Ok(list) => {
                    s.stok.history_movements = list;
                    s.stok.history_page = 1;
                }
                Err(err) => {
                    app_ctx::toast_error(s, tx, "Gagal memuat riwayat stok", &err);
                    s.stok.history_error = Some(err);
                }
            }
            true
        },
    );
    if !started {
        s.stok.history_loading = false;
    }
}

pub fn open_history(s: &mut AppState, item: &StockItem) {
    s.stok.active_item_id = Some(item.id.clone());
    s.stok.history_target = Some(item.clone());
    s.stok.history_movements.clear();
    s.stok.history_error = None;
    s.stok.history_page = 1;
    s.stok.history_modal_open = true;
    load_history(s);
}

fn format_movement_qty(mov: &StockMovement, unit: &str) -> String {
    let abs_or_signed = match mov.r#type.as_str() {
        "in" => format!("+{}", format_qty(Some(mov.qty), 3)),
        "out" => format!("-{}", format_qty(Some(mov.qty), 3)),
        _ if mov.qty > 0.0 => format!("+{}", format_qty(Some(mov.qty), 3)),
        _ => format_qty(Some(mov.qty), 3),
    };
    if unit.is_empty() {
        abs_or_signed
    } else {
        format!("{abs_or_signed} {unit}")
    }
}

fn render_history_modal(s: &AppState, t: &ThemeTokens, k: &Kit, overlays: &mut Vec<El>) {
    let state = &s.stok;
    let title = match &state.history_target {
        Some(target) => format!("Riwayat mutasi: {}", target.name),
        None => "Riwayat mutasi stok".to_string(),
    };

    let mut body = col().w_full().gap(14.0);
    if let Some(target) = &state.history_target {
        let summary_row = row()
            .w_full()
            .justify_between()
            .items_center()
            .gap(12.0)
            .child(
                text(if state.history_movements.is_empty() {
                    "Catatan masuk, keluar transaksi, dan koreksi stok.".to_string()
                } else {
                    format!(
                        "Menampilkan {} pergerakan stok (masuk, keluar, dan koreksi).",
                        state.history_movements.len()
                    )
                })
                .font(body_style(13.0, 400.0))
                .color(t.text_secondary)
                .wrap(),
            )
            .child(
                el()
                    .px(10.0)
                    .py(6.0)
                    .radius(6.0)
                    .fill(t.bg_subtle)
                    .border(1.0, t.border)
                    .child(
                        text(format!(
                            "Stok: {} {}",
                            format_qty(Some(target.qty), 3),
                            target.unit
                        ))
                        .font(body_style(13.0, 600.0))
                        .color(t.text_primary),
                    ),
            );
        body = body.child(summary_row);

        if state.history_loading {
            body = body.child(
                el()
                    .key("stok-history-loading")
                    .w_full()
                    .padding(24.0)
                    .center()
                    .radius(6.0)
                    .fill(t.bg_subtle)
                    .border(1.0, t.border)
                    .child(
                        text("Memuat riwayat pergerakan…")
                            .font(body_style(13.0, 500.0))
                            .color(t.text_secondary),
                    ),
            );
        } else if let Some(err) = &state.history_error {
            body = body.child(
                app_ctx::error_banner("stok-history-error", "Gagal memuat riwayat pergerakan.", err)
                    .on_retry(|s: &mut AppState| load_history(s))
                    .build(t, k),
            );
        } else if state.history_movements.is_empty() {
            body = body.child(
                EmptyState::new(format!("Belum ada pergerakan untuk \"{}\"", target.name))
                    .key("stok-history-empty")
                    .description("Barang ini belum memiliki catatan masuk, keluar, atau koreksi stok.")
                    .build(t),
            );
        } else {
            let m = PagerMetrics::compute(
                state.history_page,
                state.history_movements.len(),
                MOVEMENTS_PAGE_SIZE,
            );
            let visible_len = m.slice(&state.history_movements).len();
            let row_height = 28.0;
            let header_height = 30.0;
            let tokens = *t;
            let unit = target.unit.clone();
            let table = Table::new(
                |s: &AppState| &s.stok.history_table,
                |s: &mut AppState| &mut s.stok.history_table,
                |s: &AppState| history_paged(&s.stok).len(),
                |s: &AppState, i| std::borrow::Cow::Owned(history_paged(&s.stok)[i].id.clone()),
            )
            .key("stok-history-table")
            .name("Tabel riwayat pergerakan stok")
            .column(TableColumn::new("time", "Waktu").width(150.0))
            .column(TableColumn::new("kind", "Jenis").width(84.0))
            .column(TableColumn::new("qty", "Jumlah").width(120.0))
            .column(TableColumn::new("note", "Catatan").flex(1.0).min(160.0))
            .cell(move |s: &AppState, i, col| {
                let rows = history_paged(&s.stok);
                let mov = rows[i];
                match col {
                    "time" => Cell::text(format_date_time(&mov.created_at)),
                    "kind" => match mov.r#type.as_str() {
                        "in" => Cell::text(movement_type_label(StockMovementType::In))
                            .color(tokens.success),
                        "out" => Cell::text(movement_type_label(StockMovementType::Out))
                            .color(tokens.text_secondary),
                        _ => Cell::text(movement_type_label(StockMovementType::Adjust))
                            .color(tokens.warning),
                    },
                    "qty" => Cell::text(format_movement_qty(mov, &unit)),
                    _ => match mov.note.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                        Some(note) => Cell::text(note.to_string()),
                        None => Cell::text("–").muted(),
                    },
                }
            })
            .build(s, k)
            .h((visible_len as f32 * row_height) + header_height);

            body = body.child(table);

            if let Some(pager) = Pager::new(
                "stok-history-pager",
                m.page,
                state.history_movements.len(),
                MOVEMENTS_PAGE_SIZE,
                "pergerakan stok",
            )
            .on_page(|s: &mut AppState, page, _| s.stok.history_page = page)
            .build(t, k)
            {
                body = body.child(pager);
            }
        }
    }

    let footer = row().gap(8.0).items_center().child(
        Button::new("Tutup")
            .skin(secondary_button_skin(t, k))
            .on_press(|s: &mut AppState, _: &mut Tx| s.stok.history_modal_open = false)
            .build(k)
            .key("stok-history-close-btn"),
    );

    Modal::new("stok-history-modal", title)
        .open(state.history_modal_open)
        .width(720.0)
        .body_scrollable(true)
        .on_close(|s: &mut AppState| s.stok.history_modal_open = false)
        .child(body)
        .footer(footer)
        .build(k, overlays);
}

pub fn open_delete(s: &mut AppState, item: &StockItem) {
    s.stok.active_item_id = Some(item.id.clone());
    s.stok.delete_target = Some(item.clone());
    s.stok.delete_busy = false;
}

pub fn confirm_delete(s: &mut AppState) {
    let Some(target) = s.stok.delete_target.clone() else {
        return;
    };
    if s.stok.delete_busy {
        return;
    }
    if s.backend.is_none() {
        s.stok.delete_target = None;
        return;
    }
    s.stok.delete_busy = true;
    let id = target.id;
    let name = target.name;
    let started = app_ctx::run_job(
        s,
        "stok.delete",
        move |b| b.stock_delete(id),
        move |s, tx, res| {
            s.stok.delete_busy = false;
            match res {
                Ok(()) => {
                    s.toasts.success("Item stok dihapus", Some(name), tx);
                    s.stok.delete_target = None;
                    load(s);
                }
                Err(err) => {
                    app_ctx::toast_error(s, tx, "Gagal menghapus item stok", &err);
                }
            }
            true
        },
    );
    if !started {
        s.stok.delete_busy = false;
    }
}

fn render_delete_dialog(s: &AppState, t: &ThemeTokens, k: &Kit, overlays: &mut Vec<El>) {
    let state = &s.stok;
    let target = state.delete_target.as_ref();
    let title = target.map_or_else(
        || "Hapus barang?".to_string(),
        |item| format!("Hapus \"{}\"?", item.name),
    );
    let message = target.map_or_else(String::new, |item| {
        format!(
            "Barang \"{}\" akan dihapus dari daftar stok aktif dan tidak lagi berkurang otomatis saat transaksi baru. Riwayat pergerakan lama tetap tersimpan.",
            item.name
        )
    });

    ConfirmDialog::new("stok-delete-confirm", title, message)
        .open(target.is_some())
        .danger(true)
        .busy(state.delete_busy)
        .confirm_label("Hapus barang")
        .cancel_label("Batal")
        .on_confirm(|s: &mut AppState| confirm_delete(s))
        .on_cancel(|s: &mut AppState| {
            if !s.stok.delete_busy {
                s.stok.delete_target = None;
            }
        })
        .build(t, k, overlays);
}

fn action_cell(item: &StockItem, t: &ThemeTokens, k: &Kit) -> El {
    let item_mutasi = item.clone();
    let item_riwayat = item.clone();
    let item_ubah = item.clone();
    let item_hapus = item.clone();
    row()
        .gap(4.0)
        .items_center()
        .child(
            Button::new("Mutasi")
                .control_size(ControlSize::Small)
                .skin(secondary_button_skin(t, k))
                .help(format!("Mutasi stok {}", item.name))
                .on_press(move |s: &mut AppState, _: &mut Tx| open_move(s, &item_mutasi))
                .build(k)
                .key(format!("stok-act-mutasi-{}", item.id)),
        )
        .child(
            Button::new("Riwayat")
                .control_size(ControlSize::Small)
                .skin(secondary_button_skin(t, k))
                .help(format!("Riwayat mutasi {}", item.name))
                .on_press(move |s: &mut AppState, _: &mut Tx| open_history(s, &item_riwayat))
                .build(k)
                .key(format!("stok-act-riwayat-{}", item.id)),
        )
        .child(
            Button::new("Ubah")
                .control_size(ControlSize::Small)
                .skin(secondary_button_skin(t, k))
                .help(format!("Ubah {}", item.name))
                .on_press(move |s: &mut AppState, _: &mut Tx| open_edit_item(s, &item_ubah))
                .build(k)
                .key(format!("stok-act-ubah-{}", item.id)),
        )
        .child(
            Button::new("Hapus")
                .control_size(ControlSize::Small)
                .skin(danger_outline_button_skin(t, k))
                .help(format!("Hapus {}", item.name))
                .on_press(move |s: &mut AppState, _: &mut Tx| open_delete(s, &item_hapus))
                .build(k)
                .key(format!("stok-act-hapus-{}", item.id)),
        )
}

pub fn view(
    s: &AppState,
    _cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    render_item_modal(s, t, k, overlays);
    render_move_modal(s, t, k, overlays);
    render_history_modal(s, t, k, overlays);
    render_delete_dialog(s, t, k, overlays);
    let state = &s.stok;
    let mut card = section_card(t, k);
    let low = state.items.iter().filter(|item| item.is_low).count();
    let tanpa_modal = state.items.iter().filter(|item| item.cost_missing).count();
    let mut controls = row().w_full().flex_wrap().gap(8.0).items_center().child(
        TextInput::new(&state.search)
            .label("Cari item stok")
            .placeholder("Cari nama atau satuan")
            .on_edit(|s: &mut AppState| &mut s.stok.search)
            .on_change(|s: &mut AppState, _| s.stok.page = 1)
            .build(k)
            .key("stok-search"),
    );
    for (filter, key, label) in [
        (0, "stok-filter-semua", "Semua"),
        (1, "stok-filter-menipis", "Menipis"),
        (2, "stok-filter-habis", "Habis"),
        (3, "stok-filter-modal", "Modal kosong"),
    ] {
        if filter == 3 && tanpa_modal == 0 && state.filter != 3 {
            continue;
        }
        let active = state.filter == filter;
        controls = controls.child(
            Button::new(label)
                .skin(filter_button_skin(t, k, active))
                .pressed(active)
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.stok.filter = filter;
                    s.stok.page = 1;
                })
                .build(k)
                .key(key),
        );
    }
    card = card.child(controls);
    if state.loading {
        card = card.child(text("Memuat daftar stok…").color(t.text_secondary));
    } else if let Some(err) = &state.error {
        card = card.child(
            app_ctx::error_banner("stok-error", "Gagal memuat daftar stok.", err)
                .variant(ErrorBannerVariant::Empty)
                .on_retry(|s: &mut AppState| load(s))
                .build(t, k),
        );
    } else {
        let items = filtered(state);
        if items.is_empty() {
            let empty_title = if state.items.is_empty() {
                "Belum ada item stok."
            } else if state.filter == 1 {
                "Tidak ada stok menipis."
            } else if state.filter == 2 {
                "Tidak ada stok habis."
            } else if state.filter == 3 {
                "Tidak ada barang yang modalnya belum diisi."
            } else {
                "Tidak ada item stok yang sesuai."
            };
            let empty_desc = if state.items.is_empty() {
                "Tambahkan satu per satu, atau import sekaligus dari Excel."
            } else if state.filter == 1 && state.search.text.trim().is_empty() {
                "Semua barang stok saat ini berada di atas batas minimum."
            } else {
                "Coba kata kunci lain atau reset filter untuk melihat semua barang."
            };
            let empty_action = if state.items.is_empty() {
                Button::new("Tambah item stok")
                    .skin(primary_button_skin(t, k))
                    .icon(&icons::PLUS)
                    .on_press(|s: &mut AppState, _: &mut Tx| open_create_item(s))
                    .build(k)
                    .key("stok-empty-add-btn")
            } else {
                Button::new("Reset filter")
                    .skin(secondary_button_skin(t, k))
                    .on_press(|s: &mut AppState, _: &mut Tx| {
                        s.stok.search = TextEdit::new("");
                        s.stok.filter = 0;
                        s.stok.page = 1;
                    })
                    .build(k)
                    .key("stok-empty-reset-btn")
            };
            let mut empty = EmptyState::new(empty_title)
                .key("stok-empty")
                .description(empty_desc)
                .action(empty_action);
            if state.items.is_empty() {
                empty = empty.action(impor_ui::tombol_buka("stok-empty-impor-btn", t, k));
            }
            card = card.child(empty.build(t));
        } else {
            let m = PagerMetrics::compute(state.page, items.len(), STOCK_PAGE_SIZE);
            let visible_len = m.slice(&items).len();
            let row_height = 36.0;
            let header_height = 34.0;
            let tokens = *t;
            let kit = k.clone();
            let table = Table::new(
                |s: &AppState| &s.stok.table,
                |s: &mut AppState| &mut s.stok.table,
                |s: &AppState| paged(&s.stok).len(),
                |s: &AppState, i| std::borrow::Cow::Owned(paged(&s.stok)[i].id.clone()),
            )
            .style(TableStyle {
                row_height,
                header_height,
                ..TableStyle::from_kit(k)
            })
            .name("Tabel daftar stok barang")
            // Jendela sempit menggulir kolom data; tombol aksi tetap terlihat.
            .scroll_wide(true)
            .frozen_trailing_columns(1)
            .column(
                TableColumn::new("name", "Nama")
                    .flex(2.0)
                    .min(140.0)
                    .sortable(),
            )
            .column(TableColumn::new("unit", "Satuan").width(80.0).sortable())
            .column(TableColumn::new("qty", "Qty").width(80.0).sortable())
            .column(TableColumn::new("cost", "Modal").width(104.0).sortable())
            .column(TableColumn::new("min", "Minimum").width(84.0).sortable())
            .column(TableColumn::new("status", "Status").width(90.0).sortable())
            .column(
                TableColumn::new("actions", "Aksi")
                    .width(272.0)
                    .resizable(false),
            )
            .cell(move |s: &AppState, i, col| {
                let items = paged(&s.stok);
                let item = items[i];
                match col {
                    "name" => Cell::text(item.name.clone()),
                    "unit" => Cell::text(item.unit.clone()),
                    "qty" => Cell::text(format_qty(Some(item.qty), 3)),
                    "cost" if item.cost_missing => Cell::text("Belum diisi").color(tokens.warning),
                    "cost" => match item.unit_cost {
                        Some(v) => Cell::text(format_modal(v)),
                        None => Cell::text("-").muted(),
                    },
                    "min" => Cell::text(format_qty(Some(item.min_qty), 3)),
                    "actions" => Cell::el(action_cell(item, &tokens, &kit)),
                    _ if item.qty <= 0.0 => Cell::text("Habis").color(tokens.danger),
                    _ if item.is_low => Cell::text("Menipis").color(tokens.warning),
                    _ => Cell::text("Aman").color(tokens.success),
                }
            })
            .on_sort(|s: &mut AppState, col, dir, _| {
                s.stok.sort = Some((col.to_owned(), dir));
                s.stok.page = 1;
            })
            .build(s, k)
            .h((visible_len as f32 * row_height) + header_height);
            card = card.child(table);
            if let Some(pager) =
                Pager::new("stok-pager", m.page, items.len(), STOCK_PAGE_SIZE, "barang stok")
                    .on_page(|s: &mut AppState, page, _| s.stok.page = page)
                    .build(t, k)
            {
                card = card.child(pager);
            }
        }
    }
    let add_btn = Button::new("Tambah item stok")
        .skin(primary_button_skin(t, k))
        .icon(&icons::PLUS)
        .on_press(|s: &mut AppState, _: &mut Tx| open_create_item(s))
        .build(k)
        .key("stok-add-btn");
    let mut page = col().key("page-stok").w_full().gap(20.0).child(
        row()
            .w_full()
            .justify_between()
            .items_center()
            .gap(16.0)
            .child(col().grow(1.0).min_w(0.0).child(page_header(
                "Stok",
                "Pantau stok kertas, toner, bahan jilid, dan riwayat pergerakan.",
                t,
            )))
            .child(impor_ui::tombol_buka("stok-impor-btn", t, k))
            .child(add_btn),
    );
    if !state.loading && state.error.is_none() && low > 0 {
        page = page.child(
            Callout::warning()
                .role("region")
                .label("Peringatan stok menipis")
                .icon(&icons::ALERT)
                .description(format!(
                    "Ada {low} item stok menipis (sama atau di bawah batas minimum)."
                ))
                .build(k)
                .key("stok-low-notice"),
        );
    }
    if !state.loading && state.error.is_none() && tanpa_modal > 0 {
        page = page.child(
            Callout::info()
                .role("region")
                .label("Harga modal belum lengkap")
                .description(format!(
                    "Modal {tanpa_modal} barang belum diisi, jadi labanya belum bisa dihitung. Klik Ubah pada barangnya untuk mengisi."
                ))
                .build(k)
                .key("stok-modal-notice"),
        );
    }
    page.child(card)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use fotocopy_core::stock::{MoveInput, StockItemInput};
    use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};

    use super::*;
    use crate::app_with_temp_backend;
    use crate::pages::NavPage;

    #[track_caller]
    fn wait_until(rt: &mut Runtime<AppState>, mut cond: impl FnMut(&AppState) -> bool) {
        for _ in 0..300 {
            rt.frame(0.016);
            if cond(&rt.state) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!(
            "timeout menunggu kondisi stok: loading={}, items={}, error={:?}, item_modal={}, item_saving={}, move_modal={}, move_saving={}, history_modal={}, history_loading={}, delete_target={}, delete_busy={}",
            rt.state.stok.loading,
            rt.state.stok.items.len(),
            rt.state.stok.error,
            rt.state.stok.item_modal_open,
            rt.state.stok.item_saving,
            rt.state.stok.move_modal_open,
            rt.state.stok.move_saving,
            rt.state.stok.history_modal_open,
            rt.state.stok.history_loading,
            rt.state.stok.delete_target.is_some(),
            rt.state.stok.delete_busy,
        );
    }

    fn click_key(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("elemen dengan key '{key}' harus ada"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    fn type_text(rt: &mut Runtime<AppState>, value: &str) {
        for ch in value.chars() {
            rt.key(KeyEvent {
                key: Key::Text(ch.to_string()),
                mods: Mods::default(),
            });
        }
        rt.frame(0.016);
    }

    #[test]
    fn headless_stok_muat_tambah_ubah_mutasi_cari_urut_riwayat_dan_hapus() {
        let dir = tempfile::tempdir().unwrap();
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
        let mut rt = app.headless_runtime((1160.0, 960.0), Env::default());
        rt.frame(0.0);
        click_key(&mut rt, "nav-stok");

        // 1. Muat awal kosong -> EmptyState tampil.
        wait_until(&mut rt, |s| !s.stok.loading);
        assert!(rt.state.stok.items.is_empty());
        assert!(rt.find("stok-empty").is_some());

        // 2. Tambah item baru melalui modal + cek validasi form.
        click_key(&mut rt, "stok-add-btn");
        assert!(rt.state.stok.item_modal_open);
        assert!(rt.find("stok-item-modal-dialog").is_some());

        // Validasi nama kosong
        click_key(&mut rt, "stok-item-save-btn");
        assert_eq!(
            rt.state.stok.item_form_error.as_deref(),
            Some("Isi nama barang terlebih dahulu.")
        );
        assert!(rt.state.stok.item_modal_open);

        // Validasi satuan kosong
        rt.update(|s, _| {
            s.stok.item_name = TextEdit::new("Kertas A4 70gr");
            s.stok.item_unit = TextEdit::new("   ");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-item-save-btn");
        assert_eq!(
            rt.state.stok.item_form_error.as_deref(),
            Some("Isi satuan barang terlebih dahulu.")
        );
        assert!(rt.state.stok.item_modal_open);

        // Validasi stok awal negatif
        rt.update(|s, _| {
            s.stok.item_unit = TextEdit::new("rim");
            s.stok.item_qty = TextEdit::new("-5");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-item-save-btn");
        assert_eq!(
            rt.state.stok.item_form_error.as_deref(),
            Some("Jumlah stok awal harus 0 atau lebih.")
        );
        assert!(rt.state.stok.item_modal_open);

        // Validasi batas minimum negatif
        rt.update(|s, _| {
            s.stok.item_qty = TextEdit::new("20");
            s.stok.item_min_qty = TextEdit::new("-1");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-item-save-btn");
        assert_eq!(
            rt.state.stok.item_form_error.as_deref(),
            Some("Batas minimum harus 0 atau lebih.")
        );
        assert!(rt.state.stok.item_modal_open);

        // Ketik via keyboard pada input batas minimum dan simpan ke DB.
        rt.update(|s, _| {
            s.stok.item_name = TextEdit::new("");
            s.stok.item_min_qty = TextEdit::new("10");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-item-name");
        type_text(&mut rt, "Kertas A4 70gr");
        click_key(&mut rt, "stok-item-save-btn");

        wait_until(&mut rt, |s| {
            !s.stok.item_saving
                && !s.stok.item_modal_open
                && !s.stok.loading
                && s.stok.items.len() == 1
        });
        let kertas_id = rt.state.stok.items[0].id.clone();
        let db_items = backend.stock_list().unwrap();
        assert_eq!(db_items.len(), 1);
        assert_eq!(db_items[0].name, "Kertas A4 70gr");
        assert_eq!(db_items[0].unit, "rim");
        assert!((db_items[0].qty - 20.0).abs() < 1e-9);
        assert!((db_items[0].min_qty - 10.0).abs() < 1e-9);
        assert!(!db_items[0].is_low);
        assert!(rt.find("stok-low-notice").is_none());

        // 3. Ubah item via tombol aksi Ubah -> naikkan batas minimum sehingga menipis.
        let edit_key = format!("stok-act-ubah-{kertas_id}");
        click_key(&mut rt, &edit_key);
        assert!(rt.state.stok.item_modal_open);
        assert_eq!(rt.state.stok.editing_id.as_deref(), Some(kertas_id.as_str()));
        rt.update(|s, _| {
            s.stok.item_name = TextEdit::new("Kertas A4 80gr");
            s.stok.item_min_qty = TextEdit::new("25");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-item-save-btn");
        wait_until(&mut rt, |s| {
            !s.stok.item_saving
                && !s.stok.item_modal_open
                && !s.stok.loading
                && s.stok.items.iter().any(|i| i.name == "Kertas A4 80gr")
        });
        let updated_db = backend.stock_list().unwrap();
        assert_eq!(updated_db[0].name, "Kertas A4 80gr");
        assert!((updated_db[0].qty - 20.0).abs() < 1e-9);
        assert!((updated_db[0].min_qty - 25.0).abs() < 1e-9);
        assert!(updated_db[0].is_low);
        assert!(rt.find("stok-low-notice").is_some());

        // 4. Mutasi stok: masuk (+15 -> 35), keluar berlebih ditolak (100 -> error core), keluar (-10 -> 25), koreksi (=8 -> 8).
        let move_key = format!("stok-act-mutasi-{kertas_id}");
        click_key(&mut rt, &move_key);
        assert!(rt.state.stok.move_modal_open);
        rt.update(|s, _| {
            s.stok.move_qty = TextEdit::new("15");
            s.stok.move_note = TextEdit::new("Restok dari supplier");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-move-save-btn");
        wait_until(&mut rt, |s| {
            !s.stok.move_saving
                && !s.stok.move_modal_open
                && !s.stok.loading
                && s.stok.items.iter().any(|i| i.id == kertas_id && (i.qty - 35.0).abs() < 1e-9)
        });
        assert!((backend.stock_list().unwrap()[0].qty - 35.0).abs() < 1e-9);

        // Keluar berlebih -> ditolak core ("Stok tidak cukup...") dan modal tetap terbuka.
        click_key(&mut rt, &move_key);
        click_key(&mut rt, "stok-move-type-out");
        assert_eq!(rt.state.stok.move_type, MoveKind::Out);
        rt.update(|s, _| {
            s.stok.move_qty = TextEdit::new("100");
            s.stok.move_note = TextEdit::new("Coba keluar berlebih");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-move-save-btn");
        wait_until(&mut rt, |s| !s.stok.move_saving && s.stok.move_error.is_some());
        assert!(rt.state.stok.move_modal_open);
        let move_err = rt.state.stok.move_error.as_deref().unwrap();
        assert!(
            move_err.contains("Stok tidak cukup"),
            "pesan core harus mengandung 'Stok tidak cukup', dapat: {move_err}"
        );
        assert!(rt.find("stok-move-form-error").is_some());
        assert!((backend.stock_list().unwrap()[0].qty - 35.0).abs() < 1e-9);

        // Keluar valid (-10 -> 25).
        rt.update(|s, _| {
            s.stok.move_qty = TextEdit::new("10");
            s.stok.move_note = TextEdit::new("Dipakai cetak skripsi");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-move-save-btn");
        wait_until(&mut rt, |s| {
            !s.stok.move_saving
                && !s.stok.move_modal_open
                && !s.stok.loading
                && s.stok.items.iter().any(|i| i.id == kertas_id && (i.qty - 25.0).abs() < 1e-9)
        });
        assert!((backend.stock_list().unwrap()[0].qty - 25.0).abs() < 1e-9);

        // Koreksi fisik absolut (= 8).
        click_key(&mut rt, &move_key);
        click_key(&mut rt, "stok-move-type-adjust");
        assert_eq!(rt.state.stok.move_type, MoveKind::Adjust);
        rt.update(|s, _| {
            s.stok.move_qty = TextEdit::new("8");
            s.stok.move_note = TextEdit::new("Hitung ulang rak");
        });
        rt.frame(0.016);
        click_key(&mut rt, "stok-move-save-btn");
        wait_until(&mut rt, |s| {
            !s.stok.move_saving
                && !s.stok.move_modal_open
                && !s.stok.loading
                && s.stok.items.iter().any(|i| i.id == kertas_id && (i.qty - 8.0).abs() < 1e-9)
        });
        assert!((backend.stock_list().unwrap()[0].qty - 8.0).abs() < 1e-9);

        // 5. Filter menipis/habis, cari, dan urutkan.
        let tinta = backend
            .stock_save(StockItemInput {
                id: None,
                name: "Tinta Hitam".to_string(),
                unit: "botol".to_string(),
                qty: 100.0,
                min_qty: 10.0,
                ..Default::default()
            })
            .unwrap();
        let spiral = backend
            .stock_save(StockItemInput {
                id: None,
                name: "Spiral Kawat".to_string(),
                unit: "pcs".to_string(),
                qty: 0.0,
                min_qty: 5.0,
                ..Default::default()
            })
            .unwrap();
        rt.update(|s, _| load(s));
        wait_until(&mut rt, |s| !s.stok.loading && s.stok.items.len() == 3);

        // Filter Menipis -> Kertas (8 <= 25) + Spiral (0 <= 5), tidak termasuk Tinta (100 > 10).
        click_key(&mut rt, "stok-filter-menipis");
        assert_eq!(filtered(&rt.state.stok).len(), 2);

        // Filter Habis -> hanya Spiral (qty == 0).
        click_key(&mut rt, "stok-filter-habis");
        let habis_items = filtered(&rt.state.stok);
        assert_eq!(habis_items.len(), 1);
        assert_eq!(habis_items[0].id, spiral.id);

        // Kembali ke Semua + cari "tinta".
        click_key(&mut rt, "stok-filter-semua");
        assert_eq!(filtered(&rt.state.stok).len(), 3);
        rt.update(|s, _| {
            s.stok.search = TextEdit::new("tinta");
            s.stok.page = 1;
        });
        rt.frame(0.016);
        let search_items = filtered(&rt.state.stok);
        assert_eq!(search_items.len(), 1);
        assert_eq!(search_items[0].id, tinta.id);

        // Reset cari + urutkan berdasar qty menaik dan menurun.
        rt.update(|s, _| {
            s.stok.search = TextEdit::new("");
            s.stok.sort = Some(("qty".to_string(), SortDir::Ascending));
        });
        rt.frame(0.016);
        let asc_qtys: Vec<f64> = filtered(&rt.state.stok).iter().map(|i| i.qty).collect();
        assert_eq!(asc_qtys, vec![0.0, 8.0, 100.0]);

        rt.update(|s, _| {
            s.stok.sort = Some(("qty".to_string(), SortDir::Descending));
        });
        rt.frame(0.016);
        let desc_qtys: Vec<f64> = filtered(&rt.state.stok).iter().map(|i| i.qty).collect();
        assert_eq!(desc_qtys, vec![100.0, 8.0, 0.0]);

        // 6. Riwayat mutasi per bahan + paginasi (> 10 catatan).
        for idx in 1..=8 {
            backend
                .stock_move(MoveInput {
                    stock_item_id: kertas_id.clone(),
                    r#type: "in".to_string(),
                    qty: 1.0,
                    note: Some(format!("Tambahan batch {idx}")),
                    ..Default::default()
                })
                .unwrap();
        }
        rt.update(|s, _| load(s));
        wait_until(&mut rt, |s| !s.stok.loading);

        let history_key = format!("stok-act-riwayat-{kertas_id}");
        click_key(&mut rt, &history_key);
        wait_until(&mut rt, |s| !s.stok.history_loading && !s.stok.history_movements.is_empty());
        assert!(rt.state.stok.history_modal_open);
        assert_eq!(rt.state.stok.history_movements.len(), 12);
        assert!(rt.find("stok-history-table").is_some());
        assert!(rt.find("stok-history-pager").is_some());
        assert_eq!(rt.state.stok.history_page, 1);

        click_key(&mut rt, "stok-history-pager-next");
        assert_eq!(rt.state.stok.history_page, 2);
        click_key(&mut rt, "stok-history-close-btn");
        assert!(!rt.state.stok.history_modal_open);

        // 7. Hapus dengan konfirmasi destruktif (batal lalu konfirmasi).
        let del_key = format!("stok-act-hapus-{}", spiral.id);
        click_key(&mut rt, &del_key);
        assert!(rt.find("stok-delete-confirm-cancel").is_some());
        assert!(rt.find("stok-delete-confirm-confirm").is_some());
        click_key(&mut rt, "stok-delete-confirm-cancel");
        assert!(rt.state.stok.delete_target.is_none());
        assert_eq!(backend.stock_list().unwrap().len(), 3);

        click_key(&mut rt, &del_key);
        click_key(&mut rt, "stok-delete-confirm-confirm");
        wait_until(&mut rt, |s| {
            !s.stok.delete_busy
                && s.stok.delete_target.is_none()
                && !s.stok.loading
                && s.stok.items.len() == 2
        });
        let remaining = backend.stock_list().unwrap();
        assert_eq!(remaining.len(), 2);
        assert!(remaining.iter().all(|i| i.id != spiral.id));
    }

    #[test]
    fn headless_stok_galat_memuat_memunculkan_error_banner_dan_coba_lagi() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();

        {
            let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
            conn.execute("ALTER TABLE stock_items RENAME TO stock_items_bak", [])
                .unwrap();
        }

        let mut rt = app.headless_runtime((1160.0, 960.0), Env::default());
        rt.frame(0.0);
        click_key(&mut rt, "nav-stok");
        wait_until(&mut rt, |s| !s.stok.loading && s.stok.error.is_some());
        assert!(rt.find("stok-error").is_some());
        assert!(rt.find("stok-error-retry").is_some());

        {
            let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
            conn.execute("ALTER TABLE stock_items_bak RENAME TO stock_items", [])
                .unwrap();
        }

        click_key(&mut rt, "stok-error-retry");
        wait_until(&mut rt, |s| !s.stok.loading && s.stok.error.is_none());
        assert!(rt.find("stok-error").is_none());
        assert!(rt.find("stok-empty").is_some());
    }

    #[test]
    #[ignore = "generator tangkapan layar headless ke docs/rune-spike/fase3-stok/"]
    fn render_stok_screenshots_fase3() {
        use std::path::PathBuf;
        use rune::tooling::HeadlessStepperConfig;
        use crate::build_app;
        use crate::theme::{ThemeId, ThemePreference};

        let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/rune-spike/fase3-stok");
        std::fs::create_dir_all(&out_dir).unwrap();

        let sample_items = vec![
            StockItem {
                id: "stk-1".into(),
                name: "Kertas HVS A4 70gr".into(),
                unit: "rim".into(),
                qty: 8.0,
                min_qty: 15.0,
                is_low: true,
                created_at: "2026-12-01T08:00:00Z".into(),
                updated_at: "2026-12-17T08:00:00Z".into(),
                ..Default::default()
            },
            StockItem {
                id: "stk-2".into(),
                name: "Tinta Hitam Epson 003".into(),
                unit: "botol".into(),
                qty: 0.0,
                min_qty: 5.0,
                is_low: true,
                created_at: "2026-12-01T08:00:00Z".into(),
                updated_at: "2026-12-17T09:00:00Z".into(),
                ..Default::default()
            },
            StockItem {
                id: "stk-3".into(),
                name: "Plastik Laminating F4".into(),
                unit: "pak".into(),
                qty: 42.0,
                min_qty: 10.0,
                is_low: false,
                created_at: "2026-12-01T08:00:00Z".into(),
                updated_at: "2026-12-17T09:30:00Z".into(),
                ..Default::default()
            },
            StockItem {
                id: "stk-4".into(),
                name: "Spiral Kawat 12mm".into(),
                unit: "pcs".into(),
                qty: 120.0,
                min_qty: 20.0,
                is_low: false,
                created_at: "2026-12-01T08:00:00Z".into(),
                updated_at: "2026-12-17T10:00:00Z".into(),
                ..Default::default()
            },
        ];
        let make_movements = || -> Vec<StockMovement> {
            (0..12)
                .map(|i| {
                    let (kind, qty, note) = match i % 3 {
                        0 => ("in", 10.0, Some("Pembelian dari supplier")),
                        1 => ("out", 4.0, Some("Transaksi #TRX-20261217-001")),
                        _ => ("adjust", -2.0, Some("Hitung ulang rak gudang")),
                    };
                    StockMovement {
                        id: format!("mov-{i}"),
                        stock_item_id: "stk-1".into(),
                        r#type: kind.into(),
                        qty,
                        note: note.map(str::to_string),
                        transaction_id: None,
                        created_at: format!("2026-12-{:02}T09:30:00Z", 17 - (i / 2)),
                    }
                })
                .collect()
        };

        let app = build_app(None, Some(NavPage::Stok));
        let mut stepper = app
            .headless_stepper(
                HeadlessStepperConfig::default()
                    .size(1160.0, 820.0)
                    .scale(1.0),
            )
            .expect("headless stepper harus berjalan");

        let mut capture = |name: &str, setup: &dyn Fn(&mut AppState)| {
            stepper.update(|s, _| setup(s));
            stepper.step_frames(3).unwrap();
            let (frame, _) = stepper.step_and_read_rgba().unwrap();
            let png = rune::encode_png_rgba8(frame.width, frame.height, &frame.bytes).unwrap();
            std::fs::write(out_dir.join(name), png).unwrap();
        };

        for (theme_slug, theme_id) in [("terang", ThemeId::Terang), ("gelap", ThemeId::Gelap)] {
            let reset_base = |s: &mut AppState| {
                s.active_page = NavPage::Stok;
                s.theme_pref = ThemePreference::Theme(theme_id);
                s.store_name = "Fotocopy Berkah Jaya".into();
                s.stok.loading = false;
                s.stok.error = None;
                s.stok.search = TextEdit::new("");
                s.stok.filter = 0;
                s.stok.page = 1;
                s.stok.item_modal_open = false;
                s.stok.move_modal_open = false;
                s.stok.history_modal_open = false;
                s.stok.delete_target = None;
            };

            // 1. Daftar terisi
            let items_c = sample_items.clone();
            capture(&format!("daftar-{theme_slug}.png"), &|s| {
                reset_base(s);
                s.stok.items = items_c.clone();
            });

            // 2. Modal tambah/ubah
            let items_c = sample_items.clone();
            capture(&format!("modal-tambah-{theme_slug}.png"), &|s| {
                reset_base(s);
                s.stok.items = items_c.clone();
                open_create_item(s);
                s.stok.item_name = TextEdit::new("Kertas Concorde A4 90gr");
                s.stok.item_unit = TextEdit::new("pak");
                s.stok.item_qty = TextEdit::new("15");
                s.stok.item_min_qty = TextEdit::new("5");
            });

            let items_c = sample_items.clone();
            capture(&format!("modal-ubah-{theme_slug}.png"), &|s| {
                reset_base(s);
                s.stok.items = items_c.clone();
                open_edit_item(s, &items_c[0]);
            });

            // 3. Modal mutasi
            let items_c = sample_items.clone();
            capture(&format!("modal-mutasi-{theme_slug}.png"), &|s| {
                reset_base(s);
                s.stok.items = items_c.clone();
                open_move_with_type(s, &items_c[0], MoveKind::Adjust);
                s.stok.move_qty = TextEdit::new("20");
                s.stok.move_note = TextEdit::new("Hitung ulang rak depan");
            });

            // 4. Riwayat mutasi per bahan
            let items_c = sample_items.clone();
            capture(&format!("riwayat-{theme_slug}.png"), &|s| {
                reset_base(s);
                s.stok.items = items_c.clone();
                s.stok.history_target = Some(items_c[0].clone());
                s.stok.history_movements = make_movements();
                s.stok.history_loading = false;
                s.stok.history_error = None;
                s.stok.history_page = 1;
                s.stok.history_modal_open = true;
            });

            // 5. Konfirmasi hapus
            let items_c = sample_items.clone();
            capture(&format!("konfirmasi-hapus-{theme_slug}.png"), &|s| {
                reset_base(s);
                s.stok.items = items_c.clone();
                open_delete(s, &items_c[1]);
            });

            // 6. Kosong
            capture(&format!("kosong-{theme_slug}.png"), &|s| {
                reset_base(s);
                s.stok.items.clear();
            });

            // 7. Galat
            capture(&format!("galat-{theme_slug}.png"), &|s| {
                reset_base(s);
                s.stok.items.clear();
                s.stok.error = Some(UiError::from("database is locked".to_string()));
            });
        }
    }
}
