//! Halaman persediaan bahan.
use crate::format::{StockMovementType, format_date_time, format_qty, movement_type_label};
use crate::pages::{body_style, info_row, page_header, section_card};
use crate::theme::ThemeTokens;
use crate::widgets::{
    ConfirmDialog, EmptyState, ErrorBanner, ErrorBannerVariant, Modal, Pager, PagerMetrics,
    danger_button_skin, primary_button_skin, secondary_button_skin,
};
use crate::{AppState, app_ctx, backend::UiError, icons};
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
    MinQty,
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
    pub item_initial_snapshot: (String, String, String, String),
    pub item_form_error: Option<String>,
    pub item_invalid_field: Option<ItemInvalidField>,
    pub item_saving: bool,

    // Modal mutasi stok
    pub move_modal_open: bool,
    pub move_target: Option<StockItem>,
    pub move_type: MoveKind,
    pub move_qty: TextEdit,
    pub move_note: TextEdit,
    pub move_initial_snapshot: (MoveKind, String, String),
    pub move_error: Option<String>,
    pub move_invalid_qty: bool,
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
    }
}

fn format_plain_number(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let rounded = value.round();
    if (value - rounded).abs() < 1e-9 {
        let normalized = if rounded == 0.0 { 0.0 } else { rounded };
        return format!("{normalized:.0}");
    }
    let s = format!("{value:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn parse_number(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if trimmed.contains(',') && !trimmed.contains('.') {
        trimmed.replace(',', ".")
    } else {
        trimmed.to_string()
    };
    normalized.parse::<f64>().ok().filter(|v| v.is_finite())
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
            (s.filter == 0 || (s.filter == 1 && i.is_low) || (s.filter == 2 && i.qty <= 0.0))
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
    s.stok.item_modal_open = true;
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
        parse_number(&s.stok.item_qty.text).unwrap_or(0.0)
    } else {
        match parse_number(&s.stok.item_qty.text) {
            Some(v) if v >= 0.0 => v,
            _ => {
                s.stok.item_form_error = Some("Jumlah stok awal harus 0 atau lebih.".to_string());
                s.stok.item_invalid_field = Some(ItemInvalidField::Qty);
                tx.focus("stok-item-qty", true);
                return;
            }
        }
    };

    let min_qty = match parse_number(&s.stok.item_min_qty.text) {
        Some(v) if v >= 0.0 => v,
        _ => {
            s.stok.item_form_error = Some("Batas minimum harus 0 atau lebih.".to_string());
            s.stok.item_invalid_field = Some(ItemInvalidField::MinQty);
            tx.focus("stok-item-min-qty", true);
            return;
        }
    };

    s.stok.item_saving = true;
    let input = StockItemInput {
        id: s.stok.editing_id.clone(),
        name,
        unit,
        qty,
        min_qty,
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
        body = body.child(
            el()
                .w_full()
                .px(12.0)
                .py(10.0)
                .radius(6.0)
                .fill(t.bg_subtle)
                .border(1.0, t.border)
                .child(
                    text("Perubahan jumlah stok item yang sudah ada dilakukan melalui tombol Masuk atau Koreksi.")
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

    let Some(qty) = parse_number(&s.stok.move_qty.text) else {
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
        let current_row = el()
            .w_full()
            .px(12.0)
            .py(8.0)
            .radius(6.0)
            .fill(t.bg_subtle)
            .border(1.0, t.border)
            .child(info_row(
                "Stok saat ini",
                &format!("{} {}", format_qty(Some(target.qty), 3), target.unit),
                t,
            ));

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

        if let Some(q) = parse_number(&state.move_qty.text) {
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
                        .font(body_style(12.5, 400.0))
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
                        .font(body_style(12.5, 600.0))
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
                    .radius(8.0)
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
                .skin(danger_button_skin(t, k))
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
    let mut controls = row().w_full().gap(8.0).items_center().child(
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
    ] {
        let active = state.filter == filter;
        let skin = if active {
            primary_button_skin(t, k)
        } else {
            secondary_button_skin(t, k)
        };
        controls = controls.child(
            Button::new(label)
                .skin(skin)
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
            } else {
                "Tidak ada item stok yang sesuai."
            };
            let empty_desc = if state.items.is_empty() {
                "Tambahkan item stok pertama seperti Kertas A4, Toner, atau Spiral Kawat."
            } else if state.filter == 1 && state.search.text.trim().is_empty() {
                "Semua barang stok saat ini berada di atas batas minimum."
            } else {
                "Coba kata kunci lain atau reset filter untuk melihat semua barang."
            };
            let empty_action = if state.items.is_empty() {
                Button::new("Tambah item stok")
                    .skin(primary_button_skin(t, k))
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
            card = card.child(
                EmptyState::new(empty_title)
                    .key("stok-empty")
                    .description(empty_desc)
                    .action(empty_action)
                    .build(t),
            );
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
            .column(
                TableColumn::new("name", "Nama")
                    .flex(2.0)
                    .min(140.0)
                    .sortable(),
            )
            .column(TableColumn::new("unit", "Satuan").width(80.0).sortable())
            .column(TableColumn::new("qty", "Qty").width(80.0).sortable())
            .column(TableColumn::new("min", "Minimum").width(84.0).sortable())
            .column(TableColumn::new("status", "Status").width(90.0).sortable())
            .column(
                TableColumn::new("actions", "Aksi")
                    .width(248.0)
                    .resizable(false),
            )
            .cell(move |s: &AppState, i, col| {
                let items = paged(&s.stok);
                let item = items[i];
                match col {
                    "name" => Cell::text(item.name.clone()),
                    "unit" => Cell::text(item.unit.clone()),
                    "qty" => Cell::text(format_qty(Some(item.qty), 3)),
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
    let mut page = col()
        .key("page-stok")
        .w_full()
        .gap(20.0)
        .child(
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
    page.child(card)
}
