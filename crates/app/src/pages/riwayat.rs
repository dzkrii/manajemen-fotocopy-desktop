//! Halaman Riwayat transaksi: filter rentang tanggal & status, ringkasan, tabel berpaginasi,
//! modal rincian transaksi, dan pembatalan transaksi dengan pengembalian stok.

mod view;

#[cfg(test)]
mod tests;

use chrono::{Datelike, Duration, Local, NaiveDate};
use fotocopy_core::transactions::{Filter, Transaction};
use rune::{Cx, El, KeyEvent, TextEdit, Tx};
use rune_kit::{DateFieldState, DateLabels, DateValue, Kit, SelectState, TableState};

use crate::backend::UiError;
use crate::format::{
    PaymentMethod, TransactionStatus, format_date_long, format_date_short, payment_method_label,
    status_label,
};
use crate::theme::ThemeTokens;
use crate::{AppState, app_ctx};

/// Jumlah transaksi per halaman pada tabel riwayat (sama seperti `PAGE_SIZE` di Svelte).
pub const PAGE_SIZE: usize = 20;

/// Pilihan cepat rentang tanggal pada halaman Riwayat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickRange {
    Today,
    SevenDays,
    All,
    Custom,
}

/// Filter status transaksi pada halaman Riwayat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StatusFilter {
    #[default]
    All,
    Selesai,
    Batal,
}

impl StatusFilter {
    /// Mengembalikan nilai string filter status untuk `fotocopy_core::transactions::Filter`.
    pub fn as_api_str(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Selesai => Some("selesai"),
            Self::Batal => Some("batal"),
        }
    }

    /// Mengembalikan ID stabil opsi dropdown `Select`.
    pub fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Selesai => "selesai",
            Self::Batal => "batal",
        }
    }

    /// Mengurai ID opsi dropdown `Select` menjadi `StatusFilter`.
    pub fn from_id(id: &str) -> Self {
        match id {
            "selesai" => Self::Selesai,
            "batal" => Self::Batal,
            _ => Self::All,
        }
    }
}

/// Ringkasan statistik daftar transaksi aktif (kartu ringkasan di atas tabel).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SummaryMetrics {
    pub total_count: usize,
    pub completed_count: usize,
    pub void_count: usize,
    pub revenue: i64,
    pub transfer_tx_count: usize,
}

impl SummaryMetrics {
    /// Menghitung jumlah transaksi dan total omzet (`total - pass_through`) hanya untuk transaksi berstatus `"selesai"`.
    pub fn compute(transactions: &[Transaction]) -> Self {
        let mut out = Self {
            total_count: transactions.len(),
            ..Self::default()
        };
        for trx in transactions {
            if trx.status == "selesai" {
                out.completed_count += 1;
                out.revenue = out.revenue.saturating_add(transaction_revenue(trx));
                if has_transfer(trx) {
                    out.transfer_tx_count += 1;
                }
            } else if trx.status == "batal" {
                out.void_count += 1;
            }
        }
        out
    }
}

/// Sub-state khusus halaman Riwayat.
pub struct RiwayatState {
    pub date_from: DateFieldState,
    pub date_to: DateFieldState,
    pub status: StatusFilter,
    pub status_select: SelectState,
    pub range_error: Option<String>,

    pub transactions: Vec<Transaction>,
    pub page: usize,
    pub table: TableState,
    pub loading: bool,
    pub loaded_once: bool,
    pub load_error: Option<UiError>,

    pub detail_open: bool,
    pub selected_id: Option<String>,
    pub selected_detail: Option<Transaction>,
    pub detail_loading: bool,
    pub detail_error: Option<UiError>,

    pub void_target: Option<Transaction>,
    pub void_reason: TextEdit,
    pub void_busy: bool,
}

impl Default for RiwayatState {
    fn default() -> Self {
        let today = today_date_value();
        Self {
            date_from: DateFieldState::new(Some(today)),
            date_to: DateFieldState::new(Some(today)),
            status: StatusFilter::All,
            status_select: SelectState::default(),
            range_error: None,

            transactions: Vec::new(),
            page: 1,
            table: TableState::new().key("riwayat-table"),
            loading: false,
            loaded_once: false,
            load_error: None,

            detail_open: false,
            selected_id: None,
            selected_detail: None,
            detail_loading: false,
            detail_error: None,

            void_target: None,
            void_reason: TextEdit::new(""),
            void_busy: false,
        }
    }
}

impl RiwayatState {
    /// Menentukan pilihan cepat rentang tanggal yang cocok dengan `date_from` dan `date_to` saat ini.
    pub fn active_quick_range(&self) -> QuickRange {
        active_quick_range(
            self.date_from.value(),
            self.date_to.value(),
            today_date_value(),
        )
    }
}

/// Mengembalikan tanggal lokal hari ini sebagai [`DateValue`].
pub(crate) fn today_date_value() -> DateValue {
    let d = Local::now().date_naive();
    naive_to_date_value(d)
}

fn naive_to_date_value(d: NaiveDate) -> DateValue {
    DateValue::new(d.year(), d.month() as u8, d.day() as u8).expect("tanggal kalender valid")
}

/// Menggeser [`DateValue`] sebanyak `days` hari kalender.
pub(crate) fn offset_date_value(base: DateValue, days: i64) -> DateValue {
    let d = NaiveDate::from_ymd_opt(base.year(), u32::from(base.month()), u32::from(base.day()))
        .expect("DateValue selalu membentuk NaiveDate valid");
    naive_to_date_value(d + Duration::days(days))
}

/// Memformat [`DateValue`] menjadi string ISO `YYYY-MM-DD` sesuai kontrak `fotocopy_core`.
pub(crate) fn date_value_to_ymd(d: DateValue) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day())
}

/// Menentukan varian [`QuickRange`] dari pasangan tanggal mulai dan akhir terhadap `today`.
pub(crate) fn active_quick_range(
    from: Option<DateValue>,
    to: Option<DateValue>,
    today: DateValue,
) -> QuickRange {
    match (from, to) {
        (None, None) => QuickRange::All,
        (Some(f), Some(t)) if f == today && t == today => QuickRange::Today,
        (Some(f), Some(t)) if f == offset_date_value(today, -6) && t == today => {
            QuickRange::SevenDays
        }
        _ => QuickRange::Custom,
    }
}

/// Mengembalikan teks ringkasan rentang tanggal aktif untuk kartu ringkasan pertama.
pub(crate) fn range_summary_value(from: Option<DateValue>, to: Option<DateValue>) -> String {
    match (from, to) {
        (Some(f), Some(t)) if f == t => format_date_long(&date_value_to_ymd(f)),
        (Some(f), Some(t)) => format!(
            "{} – {}",
            format_date_short(&date_value_to_ymd(f)),
            format_date_short(&date_value_to_ymd(t))
        ),
        (Some(f), None) => format!("Mulai {}", format_date_short(&date_value_to_ymd(f))),
        (None, Some(t)) => format!("Sampai {}", format_date_short(&date_value_to_ymd(t))),
        (None, None) => "Semua waktu".to_string(),
    }
}

/// Mengembalikan teks petunjuk rentang cepat untuk kartu ringkasan pertama.
pub(crate) fn quick_range_hint(range: QuickRange) -> &'static str {
    match range {
        QuickRange::Today => "Transaksi hari ini",
        QuickRange::SevenDays => "7 hari terakhir",
        QuickRange::All => "Seluruh periode tercatat",
        QuickRange::Custom => "Rentang tanggal kustom",
    }
}

/// Label metode pembayaran berbahasa Indonesia dari string database.
pub(crate) fn payment_method_label_str(raw: &str) -> &'static str {
    match raw {
        "transfer" => payment_method_label(PaymentMethod::Transfer),
        "qris" => payment_method_label(PaymentMethod::Qris),
        _ => payment_method_label(PaymentMethod::Tunai),
    }
}

/// Mengembalikan label Bahasa Indonesia untuk jenis entri transfer.
pub(crate) fn transfer_kind_label(raw: &str) -> &'static str {
    match raw {
        "transfer_bank" => "Transfer Bank",
        "tarik_tunai" => "Tarik Tunai",
        "topup_ewallet" => "Top Up E-Wallet",
        "bayar_tagihan" => "Bayar Tagihan",
        _ => "Lainnya",
    }
}

/// Menentukan apakah transaksi memiliki layanan transfer (`pass_through > 0` atau ada entri `transfers`).
pub(crate) fn has_transfer(trx: &Transaction) -> bool {
    trx.pass_through > 0 || trx.transfers.as_ref().is_some_and(|items| !items.is_empty())
}

/// Mengembalikan pendapatan toko dari transaksi (`total - pass_through`).
pub(crate) fn transaction_revenue(trx: &Transaction) -> i64 {
    trx.total.saturating_sub(trx.pass_through)
}

/// Label status transaksi berbahasa Indonesia dari string database.
pub(crate) fn status_label_str(raw: &str) -> &'static str {
    match raw {
        "batal" => status_label(TransactionStatus::Batal),
        _ => status_label(TransactionStatus::Selesai),
    }
}

/// Memisahkan catatan transaksi asli dengan alasan pembatalan yang disisipkan `core::transaction_void_db`.
///
/// `core` menyimpan alasan dengan format `"{catatan_lama} | Alasan batal: {alasan}"`.
pub(crate) fn split_note_and_void_reason(note: Option<&str>) -> (Option<&str>, Option<&str>) {
    let Some(raw) = note else {
        return (None, None);
    };
    if let Some((before, reason)) = raw.rsplit_once(" | Alasan batal: ") {
        let clean_note = before.trim();
        let clean_reason = reason.trim();
        return (
            (!clean_note.is_empty()).then_some(clean_note),
            (!clean_reason.is_empty()).then_some(clean_reason),
        );
    }
    if let Some(reason) = raw.strip_prefix("Alasan batal: ") {
        let clean_reason = reason.trim();
        return (None, (!clean_reason.is_empty()).then_some(clean_reason));
    }
    let clean = raw.trim();
    ((!clean.is_empty()).then_some(clean), None)
}

/// Label lokal Bahasa Indonesia untuk kontrol `DateField` dan kalender `DatePicker`.
pub(crate) fn indonesian_date_labels() -> DateLabels {
    DateLabels::new()
        .months([
            "Januari",
            "Februari",
            "Maret",
            "April",
            "Mei",
            "Juni",
            "Juli",
            "Agustus",
            "September",
            "Oktober",
            "November",
            "Desember",
        ])
        .months_short([
            "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
        ])
        .weekdays_short(["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"])
        .weekdays_full([
            "Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu",
        ])
        .prev_year("Tahun sebelumnya")
        .prev_month("Bulan sebelumnya")
        .next_month("Bulan berikutnya")
        .next_year("Tahun berikutnya")
        .calendar("Kalender")
        .choose_date("Pilih tanggal")
        .year("Tahun")
        .month("Bulan")
        .day("Hari")
        .empty("kosong")
        .month_title_pattern("{month} {year}")
        .day_label_pattern("{weekday}, {day} {month} {year}")
}

/// Menangani event keyboard di halaman Riwayat.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Dipanggil saat halaman dibuka (memuat daftar transaksi sesuai filter aktif lewat `app_ctx::run_job`).
pub fn on_enter(s: &mut AppState) {
    load_transactions(s);
}

/// Merender halaman Riwayat.
pub fn view(
    s: &AppState,
    cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    view::render(s, cx, t, k, overlays)
}

/// Memuat daftar transaksi dari `Backend::transactions_list` menggunakan `app_ctx::run_job`.
///
/// Jika `date_from > date_to`, `range_error` disetel dan pemanggilan backend dibatalkan.
pub fn load_transactions(s: &mut AppState) {
    let from = s.riwayat.date_from.value();
    let to = s.riwayat.date_to.value();
    if let (Some(f), Some(t)) = (from, to)
        && f > t
    {
        s.riwayat.range_error =
            Some("Tanggal mulai harus sebelum atau sama dengan tanggal akhir.".to_string());
        s.riwayat.loading = false;
        return;
    }

    s.riwayat.range_error = None;
    s.riwayat.load_error = None;

    if s.backend.is_none() {
        s.riwayat.loading = false;
        return;
    }

    s.riwayat.loading = true;
    let filter = Filter {
        date_from: from.map(date_value_to_ymd),
        date_to: to.map(date_value_to_ymd),
        status: s.riwayat.status.as_api_str().map(str::to_owned),
        limit: None,
    };

    let started = app_ctx::run_job(
        s,
        "riwayat.list",
        move |b| b.transactions_list(filter),
        |s, _tx, res| {
            s.riwayat.loading = false;
            match res {
                Ok(list) => {
                    s.riwayat.transactions = list;
                    s.riwayat.page = 1;
                    s.riwayat.loaded_once = true;
                }
                Err(err) => {
                    s.riwayat.load_error = Some(err);
                }
            }
            true
        },
    );
    if !started {
        s.riwayat.loading = false;
    }
}

/// Dipanggil saat nilai `DateField` mulai atau akhir berubah.
pub fn on_date_filter_changed(s: &mut AppState) {
    load_transactions(s);
}

/// Dipanggil saat pilihan status di `Select` berubah.
pub fn on_status_filter_changed(s: &mut AppState, status_id: &str) {
    s.riwayat.status = StatusFilter::from_id(status_id);
    load_transactions(s);
}

/// Menerapkan preset rentang tanggal cepat (`Hari ini`, `7 hari`, atau `Semua`) lalu memuat ulang.
pub fn apply_quick_range(s: &mut AppState, range: QuickRange) {
    let today = today_date_value();
    match range {
        QuickRange::Today => {
            s.riwayat.date_from.set_value(Some(today));
            s.riwayat.date_to.set_value(Some(today));
        }
        QuickRange::SevenDays => {
            s.riwayat.date_from.set_value(Some(offset_date_value(today, -6)));
            s.riwayat.date_to.set_value(Some(today));
        }
        QuickRange::All => {
            s.riwayat.date_from.set_value(None);
            s.riwayat.date_to.set_value(None);
        }
        QuickRange::Custom => return,
    }
    load_transactions(s);
}

/// Menghapus semua filter tanggal & status lalu memuat ulang seluruh transaksi.
pub fn reset_all_filters(s: &mut AppState) {
    s.riwayat.date_from.set_value(None);
    s.riwayat.date_to.set_value(None);
    s.riwayat.status = StatusFilter::All;
    s.riwayat.range_error = None;
    load_transactions(s);
}

/// Membuka modal detail transaksi dan memuat rincian item melalui `Backend::transaction_get`.
pub fn open_detail(s: &mut AppState, id: &str) {
    let id_owned = id.to_owned();
    s.riwayat.selected_id = Some(id_owned.clone());
    s.riwayat.detail_open = true;
    s.riwayat.detail_error = None;

    if s.backend.is_none() {
        // Fallback untuk pratinjau/scene tanpa backend: pakai ringkasan jika sudah ada.
        s.riwayat.detail_loading = false;
        s.riwayat.selected_detail = s
            .riwayat
            .transactions
            .iter()
            .find(|t| t.id == id_owned)
            .cloned();
        return;
    }

    s.riwayat.detail_loading = true;
    s.riwayat.selected_detail = None;

    let started = app_ctx::run_job(
        s,
        "riwayat.detail",
        move |b| b.transaction_get(&id_owned),
        |s, _tx, res| {
            s.riwayat.detail_loading = false;
            match res {
                Ok(detail) => {
                    s.riwayat.selected_detail = Some(detail);
                }
                Err(err) => {
                    s.riwayat.detail_error = Some(err);
                }
            }
            true
        },
    );
    if !started {
        s.riwayat.detail_loading = false;
    }
}

/// Menutup modal detail transaksi.
pub fn close_detail(s: &mut AppState) {
    s.riwayat.detail_open = false;
}

/// Membuka dialog konfirmasi pembatalan transaksi untuk `trx` jika masih berstatus `"selesai"`.
pub fn request_void(s: &mut AppState, trx: Transaction) {
    if trx.status != "selesai" || s.riwayat.void_busy {
        return;
    }
    s.riwayat.void_reason = TextEdit::new("");
    s.riwayat.void_target = Some(trx);
}

/// Mengonfirmasi pembatalan transaksi via `Backend::transaction_void`, memperbarui detail & daftar,
/// serta menampilkan toast keberhasilan atau galat.
pub fn confirm_void(s: &mut AppState) {
    if s.riwayat.void_busy {
        return;
    }
    let Some(target) = s.riwayat.void_target.clone() else {
        return;
    };
    if s.backend.is_none() {
        s.riwayat.void_target = None;
        return;
    }

    let trimmed = s.riwayat.void_reason.text.trim().to_string();
    let reason = (!trimmed.is_empty()).then_some(trimmed);
    let target_id = target.id.clone();

    s.riwayat.void_busy = true;
    let started = app_ctx::run_job(
        s,
        "riwayat.void",
        move |b| b.transaction_void(target_id, reason),
        |s, tx, res| {
            s.riwayat.void_busy = false;
            match res {
                Ok(updated) => {
                    s.riwayat.void_target = None;
                    s.riwayat.void_reason = TextEdit::new("");
                    if s.riwayat.detail_open
                        && s.riwayat.selected_id.as_deref() == Some(updated.id.as_str())
                    {
                        s.riwayat.selected_detail = Some(updated.clone());
                        s.riwayat.detail_loading = false;
                        s.riwayat.detail_error = None;
                    }
                    s.toasts.success(
                        format!("Transaksi {} dibatalkan", updated.number),
                        Some("Stok bahan otomatis dikembalikan.".to_string()),
                        tx,
                    );
                    load_transactions(s);
                }
                Err(err) => {
                    app_ctx::toast_error(s, tx, "Gagal membatalkan transaksi", &err);
                }
            }
            true
        },
    );
    if !started {
        s.riwayat.void_busy = false;
    }
}
