//! Halaman Kasir desain Etalase: katalog layanan visual di kiri dan struk hidup di kanan.

mod catalog;
mod struk;
mod success_modal;
mod transfer_modal;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use fotocopy_core::services::Service;
use rune::{Cx, El, KeyEvent, TextEdit, Tx, col, row};
use rune_kit::SelectState;

use crate::backend::UiError;
use crate::format::format_rupiah_i64;
use crate::kasir_logic::{KasirCart, TransferLine, filter_services, validate_transfer_line};
use crate::theme::ThemeTokens;
use crate::{AppState, app_ctx};

/// Sub-state khusus halaman Kasir.
pub struct KasirState {
    pub services: Vec<Service>,
    pub loading: bool,
    pub services_loaded: bool,
    pub load_error: Option<UiError>,

    pub search_edit: TextEdit,
    pub selected_category: String,
    pub highlighted_index: usize,

    pub cart: KasirCart,
    pub customer_open: bool,
    pub customer_name_edit: TextEdit,
    pub note_edit: TextEdit,
    pub paid_edit: TextEdit,
    pub paid_focused: bool,
    pub qty_edits: HashMap<String, TextEdit>,
    pub qty_focused_id: Option<String>,
    pub confirm_clear_open: bool,
    pub transfer_modal: TransferModalState,
}

/// State form modal tambah/ubah entri Transfer / BRILink.
pub struct TransferModalState {
    pub open: bool,
    pub editing_index: Option<usize>,
    pub kind: String,
    pub kind_select: SelectState,
    pub amount_raw: String,
    pub amount_edit: TextEdit,
    pub amount_focused: bool,
    pub fee_raw: String,
    pub fee_edit: TextEdit,
    pub fee_focused: bool,
    pub note_edit: TextEdit,
    pub error: Option<String>,
}

impl Default for TransferModalState {
    fn default() -> Self {
        Self {
            open: false,
            editing_index: None,
            kind: "transfer_bank".to_string(),
            kind_select: SelectState::default(),
            amount_raw: String::new(),
            amount_edit: TextEdit::new(""),
            amount_focused: false,
            fee_raw: String::new(),
            fee_edit: TextEdit::new(""),
            fee_focused: false,
            note_edit: TextEdit::new(""),
            error: None,
        }
    }
}

impl Default for KasirState {
    fn default() -> Self {
        Self {
            services: Vec::new(),
            loading: false,
            services_loaded: false,
            load_error: None,
            search_edit: TextEdit::new(""),
            selected_category: "semua".to_string(),
            highlighted_index: 0,
            cart: KasirCart::new(),
            customer_open: false,
            customer_name_edit: TextEdit::new(""),
            note_edit: TextEdit::new(""),
            paid_edit: TextEdit::new(""),
            paid_focused: false,
            qty_edits: HashMap::new(),
            qty_focused_id: None,
            confirm_clear_open: false,
            transfer_modal: TransferModalState::default(),
        }
    }
}

pub(super) fn sanitize_digits(raw: &str) -> String {
    raw.chars().filter(char::is_ascii_digit).collect()
}

pub(super) fn sanitize_signed_digits(raw: &str) -> String {
    let mut out = String::new();
    for (idx, ch) in raw.chars().enumerate() {
        if ch == '-' && idx == 0 {
            out.push(ch);
        } else if ch.is_ascii_digit() {
            out.push(ch);
        }
    }
    out
}

pub(super) fn parse_signed_digits(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "-" {
        return Some(0);
    }
    trimmed.parse::<i64>().ok()
}

pub(super) fn set_edit_preserving_focus(
    edit: &mut TextEdit,
    next: String,
    select_all_if_focused: bool,
) {
    if edit.text == next {
        return;
    }
    let len = next.len();
    edit.text = next;
    if edit.focused && select_all_if_focused {
        edit.anchor = 0;
        edit.focus = len;
    } else {
        edit.anchor = edit.anchor.min(len);
        edit.focus = edit.focus.min(len);
    }
}

pub(super) fn format_rp_field_value(raw: &str, focused: bool, allow_zero: bool) -> String {
    if focused {
        return raw.to_string();
    }
    let Some(rest) = raw.strip_prefix('-') else {
        let formatted = format_thousands_digits(raw);
        if formatted.is_empty() && allow_zero && !raw.is_empty() {
            return "0".to_string();
        }
        return formatted;
    };
    let formatted = format_thousands_digits(rest);
    if formatted.is_empty() {
        if allow_zero {
            "0".to_string()
        } else {
            String::new()
        }
    } else {
        format!("-{formatted}")
    }
}

fn format_thousands_digits(digits: &str) -> String {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return String::new();
    }
    let len = trimmed.len();
    if len <= 3 {
        return trimmed.to_string();
    }
    let mut out = String::with_capacity(len + len / 3);
    for (idx, ch) in trimmed.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

impl KasirState {
    /// Layanan hasil filter pencarian (termasuk alias `fc`/`bw`) dan kategori aktif.
    pub fn filtered_services(&self) -> Vec<&Service> {
        filter_services(&self.services, &self.search_edit.text, &self.selected_category)
    }

    /// Menjaga `highlighted_index` tetap berada di batas daftar layanan terfilter.
    pub fn clamp_highlighted_index(&mut self) {
        let len = self.filtered_services().len();
        if len == 0 {
            self.highlighted_index = 0;
        } else if self.highlighted_index >= len {
            self.highlighted_index = len - 1;
        }
    }

    /// Menyelaraskan tampilan `paid_edit` terhadap `cart.paid_input` dan status fokus.
    pub fn sync_paid_edit_from_cart(&mut self) {
        let next = if self.paid_focused {
            self.cart.paid_input.clone()
        } else if self.cart.paid() > 0 {
            format_thousands_digits(&self.cart.paid().to_string())
        } else {
            String::new()
        };
        set_edit_preserving_focus(&mut self.paid_edit, next, true);
    }

    /// Menyelaraskan `TextEdit` qty baris tertentu dari `cart`.
    pub fn sync_qty_edit_for(&mut self, service_id: &str) {
        if let Some(entry) = self.cart.cart.iter().find(|e| e.service.id == service_id) {
            self.qty_edits
                .insert(service_id.to_string(), TextEdit::new(entry.qty.to_string()));
        } else {
            self.qty_edits.remove(service_id);
            if self.qty_focused_id.as_deref() == Some(service_id) {
                self.qty_focused_id = None;
            }
        }
    }

    /// Menyelaraskan seluruh `TextEdit` keranjang dari `KasirCart`.
    pub fn sync_all_edits_from_cart(&mut self) {
        self.customer_name_edit = TextEdit::new(&self.cart.customer_name);
        self.note_edit = TextEdit::new(&self.cart.note);
        self.sync_paid_edit_from_cart();

        let mut next_qty = HashMap::with_capacity(self.cart.cart.len());
        for entry in &self.cart.cart {
            next_qty.insert(
                entry.service.id.clone(),
                TextEdit::new(entry.qty.to_string()),
            );
        }
        self.qty_edits = next_qty;
    }

    /// Menambahkan layanan ke keranjang lewat `KasirCart::add` dan menyelaraskan input.
    pub fn add_to_cart(&mut self, service: Service, qty: f64) {
        let id = service.id.clone();
        self.cart.add(service, qty);
        self.sync_qty_edit_for(&id);
        self.sync_paid_edit_from_cart();
    }

    /// Mengubah jumlah item keranjang lewat `KasirCart::update_qty`.
    pub fn update_qty(&mut self, service_id: &str, qty: f64, sync_qty_text: bool) {
        self.cart.update_qty(service_id, qty);
        if sync_qty_text || !self.cart.cart.iter().any(|e| e.service.id == service_id) {
            self.sync_qty_edit_for(service_id);
        }
        self.sync_paid_edit_from_cart();
    }

    /// Menghapus layanan dari keranjang lewat `KasirCart::remove`.
    pub fn remove_from_cart(&mut self, service_id: &str) {
        self.cart.remove(service_id);
        self.sync_qty_edit_for(service_id);
        self.sync_paid_edit_from_cart();
    }

    /// Mengosongkan keranjang lewat `KasirCart::clear` beserta seluruh state form struk.
    pub fn clear_cart(&mut self) {
        self.cart.clear();
        self.confirm_clear_open = false;
        self.customer_open = false;
        self.close_transfer_modal();
        self.qty_edits.clear();
        self.qty_focused_id = None;
        self.sync_all_edits_from_cart();
    }

    /// Mengubah metode pembayaran lewat `KasirCart::set_payment_method`.
    pub fn set_payment_method(&mut self, method: &str) {
        self.cart.submit_error = None;
        self.cart.set_payment_method(method);
        self.sync_paid_edit_from_cart();
    }

    /// Mengisi nominal bayar cepat lewat `KasirCart::set_quick_cash`.
    pub fn set_quick_cash(&mut self, amount: i64) {
        self.cart.set_quick_cash(amount);
        self.sync_paid_edit_from_cart();
    }

    /// Membuka modal untuk menambah entri Transfer / BRILink baru.
    pub fn open_add_transfer_modal(&mut self) {
        self.transfer_modal = TransferModalState {
            open: true,
            ..TransferModalState::default()
        };
    }

    /// Membuka modal untuk mengubah entri transfer pada indeks `index`.
    pub fn open_edit_transfer_modal(&mut self, index: usize) {
        let Some(entry) = self.cart.transfers.get(index) else {
            return;
        };
        let amount_raw = entry.amount.to_string();
        let fee_raw = entry.fee.to_string();
        self.transfer_modal = TransferModalState {
            open: true,
            editing_index: Some(index),
            kind: entry.kind.clone(),
            kind_select: SelectState::default(),
            amount_edit: TextEdit::new(&format_rp_field_value(&amount_raw, false, false)),
            amount_raw,
            amount_focused: false,
            fee_edit: TextEdit::new(&format_rp_field_value(&fee_raw, false, true)),
            fee_raw,
            fee_focused: false,
            note_edit: TextEdit::new(entry.note.as_deref().unwrap_or("")),
            error: None,
        };
    }

    /// Menutup modal Transfer / BRILink tanpa menyimpan perubahan.
    pub fn close_transfer_modal(&mut self) {
        self.transfer_modal.open = false;
        self.transfer_modal.editing_index = None;
        self.transfer_modal.kind_select.close();
        self.transfer_modal.error = None;
    }

    /// Memvalidasi dan menyimpan entri transfer dari modal ke keranjang.
    pub fn save_transfer_modal(&mut self) -> bool {
        let Some(amount) = parse_signed_digits(&self.transfer_modal.amount_raw) else {
            self.transfer_modal.error = Some("Nominal transfer terlalu besar.".to_string());
            return false;
        };
        let Some(fee) = parse_signed_digits(&self.transfer_modal.fee_raw) else {
            self.transfer_modal.error = Some("Biaya admin terlalu besar.".to_string());
            return false;
        };
        let line = match validate_transfer_line(
            &self.transfer_modal.kind,
            amount,
            fee,
            &self.transfer_modal.note_edit.text,
        ) {
            Ok(line) => line,
            Err(err) => {
                self.transfer_modal.error = Some(err);
                return false;
            }
        };
        if let Some(idx) = self.transfer_modal.editing_index {
            self.update_transfer(idx, line);
        } else {
            self.add_transfer(line);
        }
        self.close_transfer_modal();
        true
    }

    /// Menambahkan entri transfer ke keranjang dan menyelaraskan tampilan bayar.
    pub fn add_transfer(&mut self, line: TransferLine) {
        self.cart.add_transfer(line);
        self.sync_paid_edit_from_cart();
    }

    /// Mengubah entri transfer pada indeks `index` dan menyelaraskan tampilan bayar.
    pub fn update_transfer(&mut self, index: usize, line: TransferLine) {
        self.cart.update_transfer(index, line);
        self.sync_paid_edit_from_cart();
    }

    /// Menghapus entri transfer pada indeks `index` dan menyelaraskan tampilan bayar.
    pub fn remove_transfer(&mut self, index: usize) {
        self.cart.remove_transfer(index);
        self.sync_paid_edit_from_cart();
    }
}

/// Dipanggil saat halaman Kasir dibuka: memuat katalog layanan aktif lewat `app_ctx::run_job`.
pub fn on_enter(s: &mut AppState) {
    load_services(s);
}

/// Memuat daftar layanan aktif dari `Backend::services_list(false)`.
pub fn load_services(s: &mut AppState) {
    if s.backend.is_none() {
        return;
    }
    s.kasir.loading = true;
    s.kasir.load_error = None;

    let started = app_ctx::run_job(
        s,
        "kasir.services_list",
        |b| b.services_list(false),
        |s, _tx, res| {
            s.kasir.loading = false;
            match res {
                Ok(list) => {
                    s.kasir.services = list;
                    s.kasir.services_loaded = true;
                    s.kasir.clamp_highlighted_index();
                }
                Err(err) => {
                    s.kasir.load_error = Some(err);
                }
            }
            true
        },
    );
    if !started {
        s.kasir.loading = false;
    }
}

/// Memvalidasi dan mengirim transaksi ke `Backend::transaction_create`.
pub fn submit_checkout(s: &mut AppState, tx: &mut Tx) {
    if s.kasir.cart.submitting || s.kasir.cart.last_success.is_some() {
        return;
    }
    let Some(input) = s.kasir.cart.create_input() else {
        let has_items = !s.kasir.cart.cart.is_empty() || !s.kasir.cart.transfers.is_empty();
        if has_items
            && s.kasir.cart.payment_method() == "tunai"
            && s.kasir.cart.paid() < s.kasir.cart.grand_total()
        {
            tx.focus("kasir-paid-input", true);
        }
        return;
    };

    if s.backend.is_none() {
        s.kasir.cart.submit_error = Some("Database belum siap. Muat ulang aplikasi.".to_string());
        return;
    }

    s.kasir.cart.submitting = true;
    let started = app_ctx::run_job(
        s,
        "kasir.transaction_create",
        move |b| b.transaction_create(input),
        |s, tx, res| {
            s.kasir.cart.submitting = false;
            match res {
                Ok(trx) => {
                    let number = trx.number.clone();
                    let total = trx.total;
                    let change = trx.change;
                    s.kasir.cart.record_success(trx);
                    s.kasir.confirm_clear_open = false;
                    s.kasir.customer_open = false;
                    s.kasir.close_transfer_modal();
                    s.kasir.qty_edits.clear();
                    s.kasir.qty_focused_id = None;
                    s.kasir.sync_all_edits_from_cart();
                    s.toasts.success(
                        format!("Transaksi {number} berhasil"),
                        Some(format!(
                            "Total {} • Kembalian {}",
                            format_rupiah_i64(total),
                            format_rupiah_i64(change),
                        )),
                        tx,
                    );
                }
                Err(err) => {
                    s.kasir.cart.submit_error = Some(err.message.clone());
                    app_ctx::toast_error(s, tx, "Gagal menyimpan transaksi", &err);
                }
            }
            true
        },
    );
    if !started {
        s.kasir.cart.submitting = false;
    }
}

/// Pintasan `/` atau `F2`: memfokuskan dan memilih isi kolom pencarian layanan.
pub fn on_shortcut_cari_layanan(s: &mut AppState, tx: &mut Tx) -> bool {
    if s.kasir.cart.last_success.is_some()
        || s.kasir.confirm_clear_open
        || s.kasir.transfer_modal.open
    {
        return false;
    }
    tx.focus("kasir-search", true);
    tx.select_all_text("kasir-search");
    true
}

/// Pintasan `Ctrl+Enter`: memicu pembayaran cepat dari halaman Kasir.
pub fn on_shortcut_bayar_cepat(s: &mut AppState, tx: &mut Tx) -> bool {
    if s.kasir.cart.last_success.is_some()
        || s.kasir.confirm_clear_open
        || s.kasir.transfer_modal.open
    {
        return false;
    }
    submit_checkout(s, tx);
    true
}

/// Menangani event keyboard yang tidak ditangani kontrol terfokus di halaman Kasir.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Merender halaman Kasir desain Etalase.
pub fn view(
    s: &AppState,
    cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &rune_kit::Kit,
    overlays: &mut Vec<El>,
) -> El {
    let win_w = cx.window_width();
    let compact_vertical = win_w < 860.0;
    let struk_width = if win_w >= 1320.0 {
        368.0
    } else if win_w >= 1040.0 {
        336.0
    } else {
        312.0
    };

    success_modal::view(s.kasir.cart.last_success.as_ref(), t, k, overlays);
    transfer_modal::view(s, win_w, t, k, overlays);

    let catalog_panel = catalog::view(s, t, k, compact_vertical);
    let struk_panel = struk::view(
        s,
        t,
        k,
        overlays,
        (!compact_vertical).then_some(struk_width),
        compact_vertical,
    );

    if compact_vertical {
        col()
            .key("page-kasir")
            .w_full()
            .gap(14.0)
            .child(catalog_panel)
            .child(struk_panel)
    } else {
        row()
            .key("page-kasir")
            .w_full()
            .h_full()
            .min_h(460.0)
            .gap(14.0)
            .child(catalog_panel)
            .child(struk_panel)
    }
}
