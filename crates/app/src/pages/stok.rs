//! Halaman persediaan bahan.
use crate::format::format_qty;
use crate::pages::{body_style, page_header, section_card};
use crate::theme::ThemeTokens;
use crate::widgets::{
    EmptyState, ErrorBanner, Modal, Pager, PagerMetrics, danger_button_skin, primary_button_skin,
    secondary_button_skin,
};
use crate::{AppState, app_ctx, backend::UiError, icons};
use fotocopy_core::stock::{StockItem, StockItemInput};
use rune::{Cx, El, KeyEvent, TextEdit, Tx, col, el, row, text};
use rune_kit::{
    Button, Cell, ControlSize, Field, Kit, SortDir, Table, TableColumn, TableState, TableStyle,
    TextInput,
};

const STOCK_PAGE_SIZE: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemInvalidField {
    Name,
    Unit,
    Qty,
    MinQty,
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
    s.stok.active_item_id = Some(item.id.clone());
}

pub fn open_history(s: &mut AppState, item: &StockItem) {
    s.stok.active_item_id = Some(item.id.clone());
}

pub fn open_delete(s: &mut AppState, item: &StockItem) {
    s.stok.active_item_id = Some(item.id.clone());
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
    let state = &s.stok;
    let mut card = section_card(t, k);
    let low = state.items.iter().filter(|item| item.is_low).count();
    if low > 0 {
        card = card.child(
            text(format!(
                "Ada {low} item stok menipis (sama atau di bawah batas minimum)."
            ))
            .color(t.warning)
            .wrap(),
        );
    }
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
                .on_retry(|s: &mut AppState| load(s))
                .build(t, k),
        );
    } else {
        let items = filtered(state);
        if items.is_empty() {
            card = card.child(
                EmptyState::new(if state.items.is_empty() {
                    "Belum ada item stok."
                } else {
                    "Tidak ada item stok yang sesuai."
                })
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
    col()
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
        )
        .child(card)
}
