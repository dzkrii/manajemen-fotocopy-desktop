//! Halaman persediaan bahan.
use crate::format::format_qty;
use crate::pages::{page_header, section_card};
use crate::theme::ThemeTokens;
use crate::widgets::{
    EmptyState, Pager, PagerMetrics, danger_button_skin, primary_button_skin,
    secondary_button_skin,
};
use crate::{AppState, app_ctx, backend::UiError, icons};
use fotocopy_core::stock::StockItem;
use rune::{Cx, El, KeyEvent, TextEdit, Tx, col, row, text};
use rune_kit::{
    Button, Cell, ControlSize, Kit, SortDir, Table, TableColumn, TableState, TableStyle, TextInput,
};

const STOCK_PAGE_SIZE: usize = 20;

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
}

pub fn open_edit_item(s: &mut AppState, item: &StockItem) {
    s.stok.active_item_id = Some(item.id.clone());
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
    _overlays: &mut Vec<El>,
) -> El {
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
