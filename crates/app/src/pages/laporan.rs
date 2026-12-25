//! Halaman Laporan pendapatan, grafik tren, komposisi kategori/pembayaran, jam sibuk, dan rincian.

pub mod charts_view;
pub mod sections;

use std::collections::HashMap;

use chrono::{FixedOffset, Local, NaiveDate};
use fotocopy_core::reports::{DailyReport, DayTotal, Payment, RangeReport, ServiceTotal};
use fotocopy_core::services::Service;
use fotocopy_core::transactions::{Filter as TxFilter, Transaction};
use rune::{Cx, El, KeyEvent, Tx};
use rune_kit::{DateFieldState, Kit};

use crate::backend::UiError;
use crate::charts::{DonutRow, DonutState, HeatmapState};
use crate::format::{
    PaymentMethod, ServiceCategory, category_label, diff_days_inclusive, format_rupiah,
    format_rupiah_compact, month_range_local_iso, offset_local_iso_from, parse_local_ymd,
    payment_method_label, today_local_iso,
};
use crate::report_agg::{LabelValue, by_category, previous_range, top_n_with_others};
use crate::theme::ThemeTokens;
use crate::{AppState, app_ctx};

use charts_view::BarRow;
use sections::{date_value_to_ymd, render_page, ymd_to_date_value};

pub(crate) const SERVICE_PAGE_SIZE: usize = 20;
pub(crate) const DAILY_PAGE_SIZE: usize = 6;
pub(crate) const LOW_STOCK_PAGE_SIZE: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReportMode {
    #[default]
    Range,
    Daily,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RangePreset {
    Today,
    #[default]
    SevenDays,
    ThirtyDays,
    ThisMonth,
    LastMonth,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ServiceMetric {
    #[default]
    Total,
    Qty,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrendComparisonMode {
    #[default]
    Previous,
    Ma7,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DonutMode {
    #[default]
    PaymentMethod,
    Category,
}

struct RangeJobPayload {
    report: RangeReport,
    prev_report: Option<RangeReport>,
    txs_res: Result<Vec<Transaction>, String>,
    prev_txs: Vec<Transaction>,
    services_res: Result<Vec<Service>, String>,
}

struct DailyJobPayload {
    report: DailyReport,
    prev_report: Option<DailyReport>,
    txs_res: Result<Vec<Transaction>, String>,
    prev_txs: Vec<Transaction>,
    services_res: Result<Vec<Service>, String>,
}

/// Sub-state khusus halaman Laporan.
pub struct LaporanState {
    pub mode: ReportMode,
    pub reference_date: Option<NaiveDate>,

    // Katalog layanan bersama untuk pengelompokan kategori
    pub services: Vec<Service>,
    pub services_error: Option<String>,

    // Mode harian
    pub selected_date: String,
    pub daily_field: DateFieldState,
    pub daily_report: Option<DailyReport>,
    pub prev_daily_report: Option<DailyReport>,
    pub daily_txs: Vec<Transaction>,
    pub prev_daily_txs: Vec<Transaction>,
    pub daily_aux_loaded: bool,
    pub daily_aux_error: Option<String>,
    pub daily_loading: bool,
    pub daily_error: Option<UiError>,
    pub daily_service_page: usize,
    pub low_stock_page: usize,
    pub daily_service_metric: ServiceMetric,

    // Mode rentang tanggal
    pub date_from: String,
    pub date_to: String,
    pub from_field: DateFieldState,
    pub to_field: DateFieldState,
    pub active_preset: RangePreset,
    pub range_report: Option<RangeReport>,
    pub prev_range_report: Option<RangeReport>,
    pub range_txs: Vec<Transaction>,
    pub prev_range_txs: Vec<Transaction>,
    pub range_tx_loaded: bool,
    pub range_tx_error: Option<String>,
    pub range_loading: bool,
    pub range_error: Option<UiError>,
    pub range_validation_error: Option<String>,
    pub range_loaded_once: bool,
    pub hide_empty_days: bool,
    pub daily_rows_page: usize,
    pub range_service_page: usize,
    pub range_service_metric: ServiceMetric,
    pub trend_comparison_mode: TrendComparisonMode,

    // State interaksi grafik dan tabel aksesibilitas
    pub trend_hovered: Option<usize>,
    pub trend_focused: Option<usize>,
    pub trend_table_open: bool,
    pub donut_state: DonutState,
    pub donut_mode: DonutMode,
    pub donut_table_open: bool,
    pub top_services_table_open: bool,
    pub category_table_open: bool,
    pub heatmap_state: HeatmapState,
    pub heatmap_table_open: bool,
    pub stat_sparkline_open: [bool; 4],
}

impl Default for LaporanState {
    fn default() -> Self {
        let today = Local::now().date_naive();
        let date_to = today_local_iso(Some(today));
        let date_from = offset_local_iso_from(today, -6);
        let selected_date = date_to.clone();
        Self {
            mode: ReportMode::Range,
            reference_date: None,

            services: Vec::new(),
            services_error: None,

            daily_field: DateFieldState::new(ymd_to_date_value(&selected_date)),
            selected_date,
            daily_report: None,
            prev_daily_report: None,
            daily_txs: Vec::new(),
            prev_daily_txs: Vec::new(),
            daily_aux_loaded: false,
            daily_aux_error: None,
            daily_loading: false,
            daily_error: None,
            daily_service_page: 1,
            low_stock_page: 1,
            daily_service_metric: ServiceMetric::Total,

            from_field: DateFieldState::new(ymd_to_date_value(&date_from)),
            to_field: DateFieldState::new(ymd_to_date_value(&date_to)),
            date_from,
            date_to,
            active_preset: RangePreset::SevenDays,
            range_report: None,
            prev_range_report: None,
            range_txs: Vec::new(),
            prev_range_txs: Vec::new(),
            range_tx_loaded: false,
            range_tx_error: None,
            range_loading: false,
            range_error: None,
            range_validation_error: None,
            range_loaded_once: false,
            hide_empty_days: false,
            daily_rows_page: 1,
            range_service_page: 1,
            range_service_metric: ServiceMetric::Total,
            trend_comparison_mode: TrendComparisonMode::Previous,

            trend_hovered: None,
            trend_focused: None,
            trend_table_open: false,
            donut_state: DonutState::default(),
            donut_mode: DonutMode::PaymentMethod,
            donut_table_open: false,
            top_services_table_open: false,
            category_table_open: false,
            heatmap_state: HeatmapState::default(),
            heatmap_table_open: false,
            stat_sparkline_open: [false; 4],
        }
    }
}

impl LaporanState {
    pub fn today(&self) -> NaiveDate {
        self.reference_date
            .unwrap_or_else(|| Local::now().date_naive())
    }

    /// Menetapkan tanggal referensi tetap (berguna untuk pengujian deterministik di zona waktu UTC).
    pub fn set_reference_date(&mut self, date: NaiveDate) {
        self.reference_date = Some(date);
        let to = today_local_iso(Some(date));
        let from = offset_local_iso_from(date, -6);
        self.selected_date = to.clone();
        self.date_from = from;
        self.date_to = to;
        self.active_preset = RangePreset::SevenDays;
        self.sync_date_fields();
    }

    /// Menyelaraskan nilai `DateFieldState` dari string tanggal `YYYY-MM-DD`.
    pub fn sync_date_fields(&mut self) {
        self.from_field
            .set_value(ymd_to_date_value(&self.date_from));
        self.to_field.set_value(ymd_to_date_value(&self.date_to));
        self.daily_field
            .set_value(ymd_to_date_value(&self.selected_date));
    }
}

/// Menangani event keyboard di halaman Laporan.
pub fn handle_key(_s: &mut AppState, _ev: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// Merender halaman Laporan.
pub fn view(
    s: &AppState,
    cx: &mut Cx<AppState>,
    t: &ThemeTokens,
    k: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let (window_w, _) = cx.window_size();
    let reduced_motion = cx.system_reduced_motion();
    render_page(s, window_w, reduced_motion, t, k, overlays)
}

/// Dipanggil saat halaman dibuka (memuat laporan awal melalui `app_ctx::run_job`).
pub fn on_enter(s: &mut AppState) {
    match s.laporan.mode {
        ReportMode::Range => load_range_report(s),
        ReportMode::Daily => load_daily_report(s),
    }
}

/// Berpindah antara mode `Rentang tanggal` dan `Harian` serta memuat data jika belum dimuat.
pub fn switch_mode(s: &mut AppState, next: ReportMode, tx: &mut Tx) {
    if s.laporan.mode != next {
        s.laporan.mode = next;
        s.laporan.donut_state.clear();
        s.laporan.heatmap_state.clear();
        s.laporan.trend_hovered = None;
        s.laporan.trend_focused = None;
        tx.instant();
    }
    match next {
        ReportMode::Range => {
            if !s.laporan.range_loaded_once && !s.laporan.range_loading {
                load_range_report(s);
            }
        }
        ReportMode::Daily => {
            if s.laporan.daily_report.is_none() && !s.laporan.daily_loading {
                load_daily_report(s);
            }
        }
    }
}

/// Menerapkan preset rentang tanggal lalu memuat ulang data dari backend.
pub fn apply_range_preset(s: &mut AppState, preset: RangePreset) {
    let today = s.laporan.today();
    let today_iso = today_local_iso(Some(today));
    s.laporan.active_preset = preset;
    match preset {
        RangePreset::Today => {
            s.laporan.date_from = today_iso.clone();
            s.laporan.date_to = today_iso;
        }
        RangePreset::SevenDays => {
            s.laporan.date_from = offset_local_iso_from(today, -6);
            s.laporan.date_to = today_iso;
        }
        RangePreset::ThirtyDays => {
            s.laporan.date_from = offset_local_iso_from(today, -29);
            s.laporan.date_to = today_iso;
        }
        RangePreset::ThisMonth => {
            let (from, to) = month_range_local_iso(0, Some(today));
            s.laporan.date_from = from;
            s.laporan.date_to = to;
        }
        RangePreset::LastMonth => {
            let (from, to) = month_range_local_iso(-1, Some(today));
            s.laporan.date_from = from;
            s.laporan.date_to = to;
        }
        RangePreset::Custom => {}
    }
    s.laporan.sync_date_fields();
    load_range_report(s);
}

/// Membaca input dari kedua `DateField` kustom, memvalidasi, dan memuat ulang laporan rentang.
pub fn apply_custom_range(s: &mut AppState) {
    s.laporan.active_preset = RangePreset::Custom;
    s.laporan.date_from = s
        .laporan
        .from_field
        .value()
        .map(date_value_to_ymd)
        .unwrap_or_default();
    s.laporan.date_to = s
        .laporan
        .to_field
        .value()
        .map(date_value_to_ymd)
        .unwrap_or_default();
    load_range_report(s);
}

/// Memilih tanggal untuk laporan harian dan memuat ulang dari backend.
pub fn pick_daily_date(s: &mut AppState, date_ymd: String) {
    s.laporan.selected_date = date_ymd;
    s.laporan.sync_date_fields();
    load_daily_report(s);
}

pub fn validate_range(from: &str, to: &str) -> Option<String> {
    if from.trim().is_empty() || to.trim().is_empty() {
        return Some("Tanggal mulai dan tanggal akhir wajib diisi.".to_string());
    }
    if parse_local_ymd(from).is_none() || parse_local_ymd(to).is_none() {
        return Some("Format tanggal tidak valid. Gunakan format YYYY-MM-DD.".to_string());
    }
    let Some(days) = diff_days_inclusive(from, to) else {
        return Some("Format tanggal tidak valid. Gunakan format YYYY-MM-DD.".to_string());
    };
    if days < 1 {
        return Some("Tanggal mulai harus sebelum atau sama dengan tanggal akhir.".to_string());
    }
    if days > 366 {
        return Some(format!(
            "Rentang tanggal maksimal 366 hari (saat ini dipilih {days} hari)."
        ));
    }
    None
}

/// Memuat laporan rentang tanggal, periode pembanding, daftar transaksi, dan daftar layanan.
pub fn load_range_report(s: &mut AppState) {
    let from = s.laporan.date_from.clone();
    let to = s.laporan.date_to.clone();
    if let Some(msg) = validate_range(&from, &to) {
        s.laporan.range_validation_error = Some(msg);
        s.laporan.range_loading = false;
        return;
    }

    s.laporan.range_validation_error = None;
    if s.backend.is_none() {
        return;
    }

    s.laporan.range_loading = true;
    s.laporan.range_error = None;
    s.laporan.range_tx_error = None;
    s.laporan.range_tx_loaded = false;

    let (prev_from, prev_to) = previous_range(&from, &to);

    let started = app_ctx::run_job(
        s,
        "laporan.range",
        move |b| {
            let report = b.report_range(&from, &to)?;
            let prev_report = if !prev_from.is_empty() && !prev_to.is_empty() {
                b.report_range(&prev_from, &prev_to).ok()
            } else {
                None
            };
            let txs_res = b
                .transactions_list(TxFilter {
                    date_from: Some(from),
                    date_to: Some(to),
                    status: None,
                    limit: None,
                })
                .map_err(|e| e.message);
            let prev_txs = if !prev_from.is_empty() && !prev_to.is_empty() {
                b.transactions_list(TxFilter {
                    date_from: Some(prev_from),
                    date_to: Some(prev_to),
                    status: None,
                    limit: None,
                })
                .unwrap_or_default()
            } else {
                Vec::new()
            };
            let services_res = b.services_list(true).map_err(|e| e.message);
            Ok(RangeJobPayload {
                report,
                prev_report,
                txs_res,
                prev_txs,
                services_res,
            })
        },
        |s, _tx, res| {
            s.laporan.range_loading = false;
            match res {
                Ok(payload) => {
                    s.laporan.range_report = Some(payload.report);
                    s.laporan.prev_range_report = payload.prev_report;
                    match payload.txs_res {
                        Ok(txs) => {
                            s.laporan.range_txs = txs;
                            s.laporan.prev_range_txs = payload.prev_txs;
                            s.laporan.range_tx_loaded = true;
                            s.laporan.range_tx_error = None;
                        }
                        Err(err_msg) => {
                            s.laporan.range_txs.clear();
                            s.laporan.prev_range_txs.clear();
                            s.laporan.range_tx_loaded = false;
                            s.laporan.range_tx_error = Some(err_msg);
                        }
                    }
                    match payload.services_res {
                        Ok(srvs) => {
                            s.laporan.services = srvs;
                            s.laporan.services_error = None;
                        }
                        Err(err_msg) => {
                            s.laporan.services_error = Some(err_msg);
                        }
                    }
                    s.laporan.range_loaded_once = true;
                    s.laporan.daily_rows_page = 1;
                    s.laporan.range_service_page = 1;
                    s.laporan.trend_hovered = None;
                    s.laporan.trend_focused = None;
                    s.laporan.donut_state.clear();
                    s.laporan.heatmap_state.clear();
                }
                Err(err) => {
                    s.laporan.range_error = Some(err);
                }
            }
            true
        },
    );

    if !started {
        s.laporan.range_loading = false;
    }
}

/// Memuat laporan harian, hari sebelumnya sebagai pembanding, transaksi, dan daftar layanan.
pub fn load_daily_report(s: &mut AppState) {
    let date = s.laporan.selected_date.clone();
    if date.trim().is_empty() || s.backend.is_none() {
        return;
    }

    s.laporan.daily_loading = true;
    s.laporan.daily_error = None;
    s.laporan.daily_aux_error = None;
    s.laporan.daily_aux_loaded = false;

    let (prev_date, _) = previous_range(&date, &date);

    let started = app_ctx::run_job(
        s,
        "laporan.daily",
        move |b| {
            let report = b.report_daily(&date)?;
            let prev_report = if !prev_date.is_empty() {
                b.report_daily(&prev_date).ok()
            } else {
                None
            };
            let txs_res = b
                .transactions_list(TxFilter {
                    date_from: Some(date.clone()),
                    date_to: Some(date),
                    status: None,
                    limit: None,
                })
                .map_err(|e| e.message);
            let prev_txs = if !prev_date.is_empty() {
                b.transactions_list(TxFilter {
                    date_from: Some(prev_date.clone()),
                    date_to: Some(prev_date),
                    status: None,
                    limit: None,
                })
                .unwrap_or_default()
            } else {
                Vec::new()
            };
            let services_res = b.services_list(true).map_err(|e| e.message);
            Ok(DailyJobPayload {
                report,
                prev_report,
                txs_res,
                prev_txs,
                services_res,
            })
        },
        |s, _tx, res| {
            s.laporan.daily_loading = false;
            match res {
                Ok(payload) => {
                    s.laporan.daily_report = Some(payload.report);
                    s.laporan.prev_daily_report = payload.prev_report;
                    match payload.txs_res {
                        Ok(txs) => {
                            s.laporan.daily_txs = txs;
                            s.laporan.prev_daily_txs = payload.prev_txs;
                            s.laporan.daily_aux_loaded = true;
                            s.laporan.daily_aux_error = None;
                        }
                        Err(err_msg) => {
                            s.laporan.daily_txs.clear();
                            s.laporan.prev_daily_txs.clear();
                            s.laporan.daily_aux_loaded = false;
                            s.laporan.daily_aux_error = Some(err_msg);
                        }
                    }
                    match payload.services_res {
                        Ok(srvs) => {
                            s.laporan.services = srvs;
                            s.laporan.services_error = None;
                        }
                        Err(err_msg) => {
                            s.laporan.services_error = Some(err_msg);
                        }
                    }
                    s.laporan.daily_service_page = 1;
                    s.laporan.low_stock_page = 1;
                    s.laporan.donut_state.clear();
                }
                Err(err) => {
                    s.laporan.daily_error = Some(err);
                }
            }
            true
        },
    );

    if !started {
        s.laporan.daily_loading = false;
    }
}

pub(crate) fn format_tile_currency(amount: f64) -> String {
    if amount.is_finite() && amount.abs() >= 100_000_000.0 {
        format_rupiah_compact(Some(amount))
    } else {
        format_rupiah(Some(amount))
    }
}

fn parse_payment_method(raw: &str) -> Option<PaymentMethod> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "tunai" => Some(PaymentMethod::Tunai),
        "transfer" => Some(PaymentMethod::Transfer),
        "qris" => Some(PaymentMethod::Qris),
        _ => None,
    }
}

fn format_payment_label(raw: &str) -> String {
    parse_payment_method(raw)
        .map(payment_method_label)
        .map(str::to_string)
        .unwrap_or_else(|| raw.to_string())
}

pub fn format_category_name(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fotocopy" => category_label(ServiceCategory::Fotocopy).to_string(),
        "print" => category_label(ServiceCategory::Print).to_string(),
        "scan" => category_label(ServiceCategory::Scan).to_string(),
        "jilid" => category_label(ServiceCategory::Jilid).to_string(),
        "laminating" => category_label(ServiceCategory::Laminating).to_string(),
        "atk" => category_label(ServiceCategory::Atk).to_string(),
        "transfer" => "Transfer".to_string(),
        "lainnya" | "" => category_label(ServiceCategory::Lainnya).to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => "Lainnya".to_string(),
            }
        }
    }
}

pub(crate) fn build_payment_donut_rows(items: &[Payment]) -> Vec<DonutRow> {
    let mut rows: Vec<DonutRow> = items
        .iter()
        .filter(|pm| pm.total > 0)
        .map(|pm| DonutRow::new(format_payment_label(&pm.method), pm.total as f64))
        .collect();
    rows.sort_by(|a, b| {
        b.value
            .partial_cmp(&a.value)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.label.cmp(&b.label))
    });
    rows
}

pub(crate) fn build_category_donut_rows(
    items: &[ServiceTotal],
    catalog: &[Service],
) -> Vec<DonutRow> {
    by_category(items, catalog)
        .into_iter()
        .filter(|row| row.total > 0)
        .map(|row| DonutRow::new(format_category_name(&row.category), row.total as f64))
        .collect()
}

pub(crate) fn build_top_service_rows(items: &[ServiceTotal], metric: ServiceMetric) -> Vec<BarRow> {
    let mapped: Vec<LabelValue> = items
        .iter()
        .map(|item| LabelValue {
            label: item.name.clone(),
            value: match metric {
                ServiceMetric::Qty => item.qty as f64,
                ServiceMetric::Total => item.total as f64,
            },
        })
        .filter(|row| row.value.is_finite() && row.value > 0.0)
        .collect();
    top_n_with_others(&mapped, 5.0)
        .into_iter()
        .map(|r| BarRow {
            label: r.label,
            value: r.value,
        })
        .collect()
}

pub(crate) fn build_category_bar_rows(items: &[ServiceTotal], catalog: &[Service]) -> Vec<BarRow> {
    by_category(items, catalog)
        .into_iter()
        .filter(|row| row.total > 0)
        .map(|row| BarRow {
            label: format_category_name(&row.category),
            value: row.total as f64,
        })
        .collect()
}

/// Menghitung sparkline tingkat pembatalan harian (%) memakai waktu lokal agar cocok dengan
/// tanggal bucket `DayTotal` dari backend, maupun WIB bila timestamp berformat UTC.
pub(crate) fn daily_cancel_sparkline(days: &[DayTotal], txs: &[Transaction]) -> Vec<f64> {
    if days.len() <= 1 {
        return Vec::new();
    }
    let wib = FixedOffset::east_opt(7 * 3600).expect("offset WIB valid");
    let mut buckets: HashMap<String, (usize, usize)> = HashMap::new();
    for tx in txs {
        let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&tx.created_at) else {
            continue;
        };
        let local_ymd = dt.with_timezone(&Local).date_naive().to_string();
        let wib_ymd = dt.with_timezone(&wib).date_naive().to_string();
        let key = if days.iter().any(|d| d.date == local_ymd) {
            local_ymd
        } else {
            wib_ymd
        };
        let entry = buckets.entry(key).or_default();
        entry.0 += 1;
        if tx.status == "batal" {
            entry.1 += 1;
        }
    }
    days.iter()
        .map(|day| match buckets.get(&day.date) {
            Some(&(total, cancelled)) if total > 0 => {
                ((cancelled as f64 / total as f64) * 1000.0).round() / 10.0
            }
            _ => 0.0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use chrono::NaiveDate;
    use fotocopy_core::reports::{DayTotal, Payment, RangeReport, ServiceTotal};
    use fotocopy_core::services::{Service, ServiceInput};
    use fotocopy_core::transactions::{CreateInput, InputItem, Transaction, TransferInput};
    use rune::{App, Env, Runtime};

    use super::*;
    use crate::app_with_temp_backend;
    use crate::backend::Backend;
    use crate::pages::NavPage;
    use crate::theme::{ThemeId, ThemePreference};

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
            "timeout menunggu state laporan: range_loading={}, range_loaded={}, range_error={:?}, daily_loading={}, daily_error={:?}",
            rt.state.laporan.range_loading,
            rt.state.laporan.range_loaded_once,
            rt.state.laporan.range_error,
            rt.state.laporan.daily_loading,
            rt.state.laporan.daily_error,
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

    fn find_a11y_text(rt: &Runtime<AppState>, needle: &str) -> bool {
        rt.accessibility_json().to_string().contains(needle)
    }

    fn find_el_text(rt: &Runtime<AppState>, key: &str) -> String {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
            .unwrap_or_default()
    }

    struct SeedTx<'a> {
        id: &'a str,
        service_id: &'a str,
        service_name: &'a str,
        qty: i64,
        unit_price: i64,
        payment_method: &'a str,
        status: &'a str,
        rfc3339_stamp: &'a str,
    }

    /// Cap waktu di test ditulis sebagai jam dinding WIB. Core menghitung "hari" memakai zona lokal
    /// host (toko di WIB), jadi agar test tidak bergantung zona mesin/CI, jam dinding WIB itu
    /// dipetakan ke jam dinding yang sama di zona host. Di host WIB hasilnya identik.
    fn host_local_stamp(stamp: &str) -> String {
        use chrono::{DateTime, FixedOffset, Local, TimeZone};
        let wib = FixedOffset::east_opt(7 * 3600).unwrap();
        let wall = DateTime::parse_from_rfc3339(stamp)
            .unwrap()
            .with_timezone(&wib)
            .naive_local();
        Local
            .from_local_datetime(&wall)
            .earliest()
            .unwrap()
            .to_utc()
            .to_rfc3339()
    }

    fn seed_tx_at(db_path: &std::path::Path, tx: SeedTx<'_>) {
        let conn = rusqlite::Connection::open(db_path).unwrap();
        let total = tx.qty * tx.unit_price;
        let stamp = host_local_stamp(tx.rfc3339_stamp);
        conn.execute(
            "INSERT INTO transactions(id,number,total,paid,\"change\",payment_method,status,created_at,updated_at) VALUES(?1,?2,?3,?3,0,?4,?5,?6,?6)",
            rusqlite::params![tx.id, format!("TRX-{}", tx.id), total, tx.payment_method, tx.status, stamp],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transaction_items(id,transaction_id,service_id,name_snapshot,unit_snapshot,qty,unit_price,subtotal,created_at,updated_at) VALUES(?1,?2,?3,?4,'lembar',?5,?6,?7,?8,?8)",
            rusqlite::params![
                format!("item-{}", tx.id),
                tx.id,
                tx.service_id,
                tx.service_name,
                tx.qty,
                tx.unit_price,
                total,
                stamp
            ],
        )
        .unwrap();
    }

    fn seed_sample_services(backend: &Backend) -> (Service, Service, Service) {
        let s1 = backend
            .service_save(ServiceInput {
                id: None,
                name: "Fotocopy A4".into(),
                category: "fotocopy".into(),
                unit: "lembar".into(),
                price: 500,
                active: true,
                tiers: vec![],
                stock_usage: vec![],
            })
            .unwrap();
        let s2 = backend
            .service_save(ServiceInput {
                id: None,
                name: "Print Warna".into(),
                category: "print".into(),
                unit: "lembar".into(),
                price: 2000,
                active: true,
                tiers: vec![],
                stock_usage: vec![],
            })
            .unwrap();
        let s3 = backend
            .service_save(ServiceInput {
                id: None,
                name: "Jilid Spiral".into(),
                category: "jilid".into(),
                unit: "jilid".into(),
                price: 10000,
                active: true,
                tiers: vec![],
                stock_usage: vec![],
            })
            .unwrap();
        (s1, s2, s3)
    }

    #[test]
    fn headless_laporan_memuat_metrik_delta_dan_ganti_periode() {
        let dir = tempfile::tempdir().unwrap();
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
        let db_path = dir.path().join("fotocopy.db");
        let (s1, s2, _s3) = seed_sample_services(&backend);

        // Gunakan tanggal tetap agar uji independen dari zona waktu mesin (UTC di CI).
        // Periode 7 hari dari 2026-12-11..=2026-12-17:
        //   - Selesai: 2026-12-15 (10.000 tunai) + 2026-12-17 (30.000 qris) = 40.000 (2 trx, rata-rata 20.000)
        //   - Batal: 2026-12-16 (1 trx) -> total 3 trx, batal 1 -> rate 33,3%
        // Periode sebelumnya 2026-12-04..=2026-12-10:
        //   - Selesai: 2026-12-08 (20.000 tunai) -> 1 trx, rata-rata 20.000
        //   - Batal: 0 -> rate 0%
        // Pakai jam 12:00:00Z sehingga tanggal lokal sama baik di UTC maupun WIB (UTC+7 = 19:00).
        seed_tx_at(
            &db_path,
            SeedTx {
                id: "t-curr-1",
                service_id: &s1.id,
                service_name: &s1.name,
                qty: 20,
                unit_price: 500,
                payment_method: "tunai",
                status: "selesai",
                rfc3339_stamp: "2026-12-15T05:00:00Z",
            },
        );
        seed_tx_at(
            &db_path,
            SeedTx {
                id: "t-curr-2",
                service_id: &s2.id,
                service_name: &s2.name,
                qty: 15,
                unit_price: 2000,
                payment_method: "qris",
                status: "selesai",
                rfc3339_stamp: "2026-12-17T07:30:00Z",
            },
        );
        seed_tx_at(
            &db_path,
            SeedTx {
                id: "t-curr-void",
                service_id: &s1.id,
                service_name: &s1.name,
                qty: 10,
                unit_price: 500,
                payment_method: "tunai",
                status: "batal",
                rfc3339_stamp: "2026-12-16T08:00:00Z",
            },
        );
        seed_tx_at(
            &db_path,
            SeedTx {
                id: "t-prev-1",
                service_id: &s2.id,
                service_name: &s2.name,
                qty: 10,
                unit_price: 2000,
                payment_method: "tunai",
                status: "selesai",
                rfc3339_stamp: "2026-12-08T06:00:00Z",
            },
        );

        let mut rt = app.headless_runtime((1280.0, 1800.0), Env::default());
        rt.frame(0.0);

        // Setel tanggal referensi tetap sebelum navigasi ke Laporan.
        rt.update(|s, _| {
            s.laporan
                .set_reference_date(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        });
        rt.frame(0.016);
        click_key(&mut rt, "nav-laporan");

        wait_until(&mut rt, |s| {
            !s.laporan.range_loading && s.laporan.range_report.is_some()
        });

        // Pastikan metrik utama & delta akurat.
        assert_eq!(find_el_text(&rt, "laporan-kpi-revenue-value"), "Rp 40.000");
        assert_eq!(find_el_text(&rt, "laporan-kpi-tx-value"), "2");
        assert_eq!(find_el_text(&rt, "laporan-kpi-basket-value"), "Rp 20.000");
        assert_eq!(find_el_text(&rt, "laporan-kpi-cancel-value"), "33,3%");
        assert_eq!(
            find_el_text(&rt, "laporan-kpi-cancel-summary"),
            "1 batal dari 3 transaksi"
        );
        // Delta omzet: 20.000 -> 40.000 = +100%
        assert!(find_a11y_text(&rt, "Naik 100%"));
        // Heatmap memuat 2 transaksi selesai pada rentang aktif.
        assert!(rt.find("laporan-heatmap-grid").is_some());

        // Ganti ke preset "Hari ini" (2026-12-17): hanya 1 transaksi (Rp 30.000, 0 batal).
        click_key(&mut rt, "laporan-preset-today");
        wait_until(&mut rt, |s| {
            !s.laporan.range_loading
                && s.laporan
                    .range_report
                    .as_ref()
                    .is_some_and(|r| r.date_from == "2026-12-17" && r.date_to == "2026-12-17")
        });
        assert_eq!(find_el_text(&rt, "laporan-kpi-revenue-value"), "Rp 30.000");
        assert_eq!(find_el_text(&rt, "laporan-kpi-tx-value"), "1");
        assert_eq!(find_el_text(&rt, "laporan-kpi-cancel-value"), "0%");

        // Uji preset "30 hari" -> mengaktifkan tombol pembanding "Rata-rata 7 hari".
        click_key(&mut rt, "laporan-preset-30days");
        wait_until(&mut rt, |s| {
            !s.laporan.range_loading
                && s.laporan
                    .range_report
                    .as_ref()
                    .is_some_and(|r| r.by_day.len() == 30)
        });
        assert!(rt.find("laporan-trend-mode-opt-1").is_some());
        click_key(&mut rt, "laporan-trend-mode-opt-1");
        assert_eq!(
            rt.state.laporan.trend_comparison_mode,
            TrendComparisonMode::Ma7
        );

        // Uji tab Harian & "Lihat tabel data" heatmap.
        click_key(&mut rt, "laporan-preset-7days");
        wait_until(&mut rt, |s| {
            !s.laporan.range_loading
                && s.laporan
                    .range_report
                    .as_ref()
                    .is_some_and(|r| r.by_day.len() == 7)
        });
        click_key(&mut rt, "laporan-heatmap-table-toggle");
        assert!(rt.find("laporan-heatmap-table").is_some());

        click_key(&mut rt, "laporan-tab-daily");
        wait_until(&mut rt, |s| {
            !s.laporan.daily_loading && s.laporan.daily_report.is_some()
        });
        assert_eq!(find_el_text(&rt, "laporan-kpi-revenue-value"), "Rp 30.000");
    }

    #[test]
    fn headless_laporan_menghitung_semua_transaksi_saat_lebih_dari_5000() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
        let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
        // 5.200 transaksi pada satu hari; 200 yang paling awal batal.
        conn.execute_batch("BEGIN").unwrap();
        for i in 0..5_200 {
            let (status, stamp) = if i < 200 {
                ("batal", "2026-12-17T02:00:00Z")
            } else {
                ("selesai", "2026-12-17T03:00:00Z")
            };
            conn.execute(
                "INSERT INTO transactions(id,number,total,paid,\"change\",payment_method,status,created_at,updated_at) VALUES(?1,?1,500,500,0,'tunai',?2,?3,?3)",
                rusqlite::params![format!("trx-{i}"), status, host_local_stamp(stamp)],
            )
            .unwrap();
        }
        conn.execute_batch("COMMIT").unwrap();

        let mut rt = app.headless_runtime((1280.0, 1800.0), Env::default());
        rt.frame(0.0);
        rt.update(|s, _| {
            s.laporan
                .set_reference_date(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        });
        rt.frame(0.016);
        click_key(&mut rt, "nav-laporan");
        wait_until(&mut rt, |s| !s.laporan.range_loading && s.laporan.range_report.is_some());
        assert_eq!(
            find_el_text(&rt, "laporan-kpi-cancel-summary"),
            "200 batal dari 5.200 transaksi"
        );

        click_key(&mut rt, "laporan-tab-daily");
        wait_until(&mut rt, |s| !s.laporan.daily_loading && s.laporan.daily_report.is_some());
        assert_eq!(
            find_el_text(&rt, "laporan-kpi-cancel-summary"),
            "200 batal dari 5.200 transaksi"
        );
    }

    #[test]
    fn headless_laporan_delta_pembatalan_berwarna_terbalik() {
        let dir = tempfile::tempdir().unwrap();
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
        let db_path = dir.path().join("fotocopy.db");
        let (s1, _, _) = seed_sample_services(&backend);

        // Periode lalu (2026-12-04..10): 2 transaksi, 1 batal (50%)
        // Periode ini (2026-12-11..17): 4 transaksi, 1 batal (25%) -> turun 50% (harus warna hijau / t.success!)
        seed_tx_at(
            &db_path,
            SeedTx {
                id: "p1",
                service_id: &s1.id,
                service_name: &s1.name,
                qty: 10,
                unit_price: 500,
                payment_method: "tunai",
                status: "selesai",
                rfc3339_stamp: "2026-12-05T05:00:00Z",
            },
        );
        seed_tx_at(
            &db_path,
            SeedTx {
                id: "p2",
                service_id: &s1.id,
                service_name: &s1.name,
                qty: 10,
                unit_price: 500,
                payment_method: "tunai",
                status: "batal",
                rfc3339_stamp: "2026-12-06T05:00:00Z",
            },
        );
        for i in 1..=3 {
            let cid = format!("c{i}");
            seed_tx_at(
                &db_path,
                SeedTx {
                    id: &cid,
                    service_id: &s1.id,
                    service_name: &s1.name,
                    qty: 10,
                    unit_price: 500,
                    payment_method: "tunai",
                    status: "selesai",
                    rfc3339_stamp: "2026-12-12T05:00:00Z",
                },
            );
        }
        seed_tx_at(
            &db_path,
            SeedTx {
                id: "c4",
                service_id: &s1.id,
                service_name: &s1.name,
                qty: 10,
                unit_price: 500,
                payment_method: "tunai",
                status: "batal",
                rfc3339_stamp: "2026-12-13T05:00:00Z",
            },
        );

        let mut rt = app.headless_runtime((1280.0, 1800.0), Env::default());
        rt.frame(0.0);
        rt.update(|s, _| {
            s.theme_pref = ThemePreference::Theme(ThemeId::Terang);
            s.laporan
                .set_reference_date(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        });
        click_key(&mut rt, "nav-laporan");
        wait_until(&mut rt, |s| !s.laporan.range_loading && s.laporan.range_report.is_some());

        // Periksa warna delta pembatalan: turun berarti baik (`t.success`).
        let tokens = crate::theme::theme_tokens(ThemeId::Terang);
        let cancel_delta_el = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("laporan-kpi-cancel-delta-text"))
            .expect("delta tile pembatalan ada");
        assert!(
            cancel_delta_el
                .text
                .as_deref()
                .is_some_and(|txt| txt.contains("↓ Turun 50%")),
            "teks delta pembatalan harus menunjukkan turun 50%, dapat: {:?}",
            cancel_delta_el.text
        );
        assert_eq!(
            cancel_delta_el.text_color,
            Some(tokens.success),
            "Penurunan tingkat pembatalan harus berwarna sukses (hijau)"
        );
    }

    #[test]
    fn headless_laporan_mengabaikan_hasil_usang_saat_ganti_periode() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app_with_temp_backend(dir.path(), NavPage::Laporan).unwrap();
        let mut rt = app.headless_runtime((1280.0, 960.0), Env::default());
        rt.frame(0.0);

        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();

        // Pekerjaan usang pada kunci "laporan.range" ditahan lebih lama daripada permintaan kedua.
        rt.update(move |s, _| {
            s.laporan.range_loading = true;
            let started = app_ctx::run_job(
                s,
                "laporan.range",
                move |_| {
                    entered_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                    Ok(RangeJobPayload {
                        report: RangeReport {
                            transfer_count: 0, transfer_volume: 0, transfer_fee_total: 0,
                            date_from: "2026-12-01".into(),
                            date_to: "2026-12-01".into(),
                            transaction_count: 99,
                            revenue: 9_999_000,
                            by_day: vec![DayTotal {
                                date: "2026-12-01".into(),
                                count: 99,
                                total: 9_999_000,
                                ..Default::default()
                            }],
                            by_payment_method: vec![],
                            by_service: vec![],
                            ..Default::default()
                        },
                        prev_report: None,
                        txs_res: Ok(vec![]),
                        prev_txs: vec![],
                        services_res: Ok(vec![]),
                    })
                },
                |s, _tx, res| {
                    if let Ok(p) = res {
                        s.laporan.range_report = Some(p.report);
                    }
                    s.laporan.range_loading = false;
                    true
                },
            );
            assert!(started);
        });
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();

        // Permintaan periode baru memakai kunci yang sama ("laporan.range") dan langsung selesai.
        rt.update(|s, _| {
            s.laporan.date_from = "2026-12-11".into();
            s.laporan.date_to = "2026-12-17".into();
            load_range_report(s);
        });
        wait_until(&mut rt, |s| {
            !s.laporan.range_loading
                && s.laporan
                    .range_report
                    .as_ref()
                    .is_some_and(|r| r.date_from == "2026-12-11")
        });

        // Lepaskan pekerjaan usang dan pastikan hasilnya dibuang (omzet tetap 0, bukan 9.999.000).
        release_tx.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        rt.frame(0.016);
        let report = rt.state.laporan.range_report.as_ref().unwrap();
        assert_eq!(report.date_from, "2026-12-11");
        assert_eq!(report.revenue, 0);
        assert_eq!(report.transaction_count, 0);
    }

    #[test]
    fn headless_laporan_keadaan_kosong_dan_galat_dengan_coba_lagi() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app_with_temp_backend(dir.path(), NavPage::Laporan).unwrap();
        let mut rt = app.headless_runtime_with_on_ready((1280.0, 960.0), Env::default());
        rt.frame(0.0);

        // Keadaan kosong (DB belum ada transaksi).
        wait_until(&mut rt, |s| !s.laporan.range_loading && s.laporan.range_report.is_some());
        assert_eq!(find_el_text(&rt, "laporan-kpi-revenue-value"), "Rp 0");
        assert!(rt.find("laporan-trend-empty").is_some());
        assert!(rt.find("laporan-range-services-section-empty").is_some());

        // Simulasikan galat DB dengan mengganti nama tabel transactions sementara.
        {
            let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
            conn.execute("ALTER TABLE transactions RENAME TO transactions_bak", [])
                .unwrap();
        }
        click_key(&mut rt, "laporan-apply-range-btn");
        wait_until(&mut rt, |s| {
            !s.laporan.range_loading && s.laporan.range_error.is_some()
        });
        assert!(rt.find("laporan-error").is_some());
        assert!(rt.find("laporan-error-retry").is_some());

        // Pulihkan tabel dan klik "Coba lagi".
        {
            let conn = rusqlite::Connection::open(dir.path().join("fotocopy.db")).unwrap();
            conn.execute("ALTER TABLE transactions_bak RENAME TO transactions", [])
                .unwrap();
        }
        click_key(&mut rt, "laporan-error-retry");
        wait_until(&mut rt, |s| {
            !s.laporan.range_loading && s.laporan.range_error.is_none()
        });
        assert!(rt.find("laporan-error").is_none());
        assert!(rt.find("laporan-kpi-revenue").is_some());

        // Validasi rentang tanggal terbalik tidak memanggil backend dan menampilkan alert.
        rt.update(|s, _| {
            s.laporan
                .from_field
                .set_value(ymd_to_date_value("2026-12-20"));
            s.laporan
                .to_field
                .set_value(ymd_to_date_value("2026-12-10"));
        });
        click_key(&mut rt, "laporan-apply-range-btn");
        assert!(rt.find("laporan-range-validation-error").is_some());
    }

    #[test]
    fn headless_laporan_date_field_berlokalisasi_indonesia() {
        let mut s = AppState {
            screen: crate::Screen::Page,
            active_page: NavPage::Laporan,
            ..Default::default()
        };
        s.laporan
            .set_reference_date(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        let app = App::new(crate::app_spec()).with_state(s);
        let mut rt = app.headless_runtime((1280.0, 960.0), Env::default());
        rt.frame(0.0);

        click_key(&mut rt, "laporan-date-from-picker");
        assert!(rt.state.laporan.from_field.is_picker_open());
        let tree = rt.accessibility_json().to_string();
        assert!(tree.contains("Desember 2026"));
        assert!(tree.contains("Bulan sebelumnya"));
    }

    fn build_populated_sample_state(theme: ThemeId) -> AppState {
        let mut s = AppState {
            screen: crate::Screen::Page,
            active_page: NavPage::Laporan,
            theme_pref: ThemePreference::Theme(theme),
            store_name: "Fotocopy Berkah Jaya".to_string(),
            ..Default::default()
        };
        let fixed_today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        s.laporan.set_reference_date(fixed_today);
        s.laporan.active_preset = RangePreset::SevenDays;
        s.laporan.range_loaded_once = true;
        s.laporan.range_tx_loaded = true;
        s.laporan.services = vec![
            Service {
                id: "s1".into(),
                name: "Fotocopy A4 BW".into(),
                category: "fotocopy".into(),
                unit: "lembar".into(),
                price: 300,
                active: true,
                created_at: "2026-12-01T00:00:00Z".into(),
                updated_at: "2026-12-01T00:00:00Z".into(),
                tiers: vec![],
                stock_usage: vec![],
            },
            Service {
                id: "s2".into(),
                name: "Print Warna A4".into(),
                category: "print".into(),
                unit: "lembar".into(),
                price: 1500,
                active: true,
                created_at: "2026-12-01T00:00:00Z".into(),
                updated_at: "2026-12-01T00:00:00Z".into(),
                tiers: vec![],
                stock_usage: vec![],
            },
            Service {
                id: "s3".into(),
                name: "Jilid Spiral".into(),
                category: "jilid".into(),
                unit: "jilid".into(),
                price: 10000,
                active: true,
                created_at: "2026-12-01T00:00:00Z".into(),
                updated_at: "2026-12-01T00:00:00Z".into(),
                tiers: vec![],
                stock_usage: vec![],
            },
            Service {
                id: "s4".into(),
                name: "Laminating KTP/F4".into(),
                category: "laminating".into(),
                unit: "lembar".into(),
                price: 4000,
                active: true,
                created_at: "2026-12-01T00:00:00Z".into(),
                updated_at: "2026-12-01T00:00:00Z".into(),
                tiers: vec![],
                stock_usage: vec![],
            },
            Service {
                id: "s5".into(),
                name: "Scan Dokumen".into(),
                category: "scan".into(),
                unit: "file".into(),
                price: 2000,
                active: true,
                created_at: "2026-12-01T00:00:00Z".into(),
                updated_at: "2026-12-01T00:00:00Z".into(),
                tiers: vec![],
                stock_usage: vec![],
            },
            Service {
                id: "s6".into(),
                name: "Map & Materai".into(),
                category: "atk".into(),
                unit: "pcs".into(),
                price: 12000,
                active: true,
                created_at: "2026-12-01T00:00:00Z".into(),
                updated_at: "2026-12-01T00:00:00Z".into(),
                tiers: vec![],
                stock_usage: vec![],
            },
        ];
        s.laporan.range_report = Some(RangeReport {
                            transfer_count: 0, transfer_volume: 0, transfer_fee_total: 0,
            date_from: "2026-12-11".into(),
            date_to: "2026-12-17".into(),
            transaction_count: 68,
            revenue: 3_585_000,
            by_day: vec![
                DayTotal {
                    date: "2026-12-11".into(),
                    count: 10,
                    total: 520_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-12".into(),
                    count: 12,
                    total: 640_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-13".into(),
                    count: 6,
                    total: 295_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-14".into(),
                    count: 9,
                    total: 460_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-15".into(),
                    count: 11,
                    total: 590_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-16".into(),
                    count: 9,
                    total: 480_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-17".into(),
                    count: 11,
                    total: 600_000,
                    ..Default::default()
                },
            ],
            by_payment_method: vec![
                Payment { method: "tunai".into(), count: 38, total: 1_950_000 },
                Payment { method: "qris".into(), count: 21, total: 1_125_000 },
                Payment { method: "transfer".into(), count: 9, total: 510_000 },
            ],
            by_service: vec![
                ServiceTotal { service_id: "s1".into(), name: "Fotocopy A4 BW".into(), qty: 4800, total: 1_440_000 },
                ServiceTotal { service_id: "s2".into(), name: "Print Warna A4".into(), qty: 640, total: 960_000 },
                ServiceTotal { service_id: "s3".into(), name: "Jilid Spiral".into(), qty: 45, total: 450_000 },
                ServiceTotal { service_id: "s4".into(), name: "Laminating KTP/F4".into(), qty: 80, total: 320_000 },
                ServiceTotal { service_id: "s5".into(), name: "Scan Dokumen".into(), qty: 115, total: 230_000 },
                ServiceTotal { service_id: "s6".into(), name: "Map & Materai".into(), qty: 15, total: 185_000 },
            ],
            ..Default::default()
        });
        s.laporan.prev_range_report = Some(RangeReport {
                            transfer_count: 0, transfer_volume: 0, transfer_fee_total: 0,
            date_from: "2026-12-04".into(),
            date_to: "2026-12-10".into(),
            transaction_count: 58,
            revenue: 2_980_000,
            by_day: vec![
                DayTotal {
                    date: "2026-12-04".into(),
                    count: 8,
                    total: 410_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-05".into(),
                    count: 10,
                    total: 510_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-06".into(),
                    count: 5,
                    total: 260_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-07".into(),
                    count: 9,
                    total: 430_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-08".into(),
                    count: 9,
                    total: 470_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-09".into(),
                    count: 8,
                    total: 420_000,
                    ..Default::default()
                },
                DayTotal {
                    date: "2026-12-10".into(),
                    count: 9,
                    total: 480_000,
                    ..Default::default()
                },
            ],
            by_payment_method: vec![],
            by_service: vec![],
            ..Default::default()
        });

        let mut txs = Vec::new();
        let wib_samples = [
            ("2026-12-11", &[(9, 4), (10, 6), (14, 5), (16, 3)][..]),
            ("2026-12-12", &[(8, 3), (10, 8), (11, 6), (15, 5)][..]),
            ("2026-12-13", &[(10, 2), (13, 3), (14, 2)][..]),
            ("2026-12-14", &[(9, 5), (11, 7), (14, 6), (17, 4)][..]),
            ("2026-12-15", &[(9, 6), (10, 9), (13, 5), (15, 7)][..]),
            ("2026-12-16", &[(8, 4), (10, 6), (14, 8), (16, 4)][..]),
            ("2026-12-17", &[(9, 5), (10, 8), (11, 6), (15, 4)][..]),
        ];
        let mut seq = 0usize;
        for (date, hours) in wib_samples {
            for &(hour, count) in hours {
                for _ in 0..count {
                    seq += 1;
                    let stamp = format!("{date}T{hour:02}:15:00+07:00");
                    txs.push(Transaction {
            pass_through: 0,
            transfers: None,
                        id: format!("tx-{seq}"),
                        number: format!("TRX-{seq:04}"),
                        total: 50_000,
                        paid: 50_000,
                        change: 0,
                        payment_method: "tunai".into(),
                        customer_name: None,
                        note: None,
                        status: "selesai".into(),
                        created_at: stamp.clone(),
                        updated_at: stamp,
                        items: None,
                    });
                }
            }
        }
        for b in 0..2 {
            let stamp = format!("2026-12-1{}T11:00:00+07:00", 4 + b);
            txs.push(Transaction {
            pass_through: 0,
            transfers: None,
                id: format!("void-{b}"),
                number: format!("TRX-VOID-{b}"),
                total: 25_000,
                paid: 25_000,
                change: 0,
                payment_method: "tunai".into(),
                customer_name: None,
                note: Some("Salah input".into()),
                status: "batal".into(),
                created_at: stamp.clone(),
                updated_at: stamp,
                items: None,
            });
        }
        s.laporan.range_txs = txs;
        s.laporan.prev_range_txs = (0..4)
            .map(|i| Transaction {
            pass_through: 0,
            transfers: None,
                id: format!("pvoid-{i}"),
                number: format!("TRX-PV-{i}"),
                total: 25_000,
                paid: 25_000,
                change: 0,
                payment_method: "tunai".into(),
                customer_name: None,
                note: None,
                status: if i == 0 { "batal" } else { "selesai" }.into(),
                created_at: "2026-12-08T10:00:00+07:00".into(),
                updated_at: "2026-12-08T10:00:00+07:00".into(),
                items: None,
            })
            .collect();
        s
    }

    #[test]
    #[ignore = "jalankan manual untuk menghasilkan tangkapan layar headless fase 3"]
    fn generate_fase3_screenshots() {
        let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/rune-spike/fase3-laporan");
        std::fs::create_dir_all(&out_dir).unwrap();

        let render_snap = |name: &str, state: AppState, size: (u32, u32)| {
            let path = out_dir.join(name);
            let size_arg = format!("{}x{}", size.0, size.1);
            App::new(crate::app_spec())
                .with_state(state)
                .args([
                    "--snap".to_string(),
                    path.to_string_lossy().into_owned(),
                    "--size".to_string(),
                    size_arg,
                ])
                .run();
        };

        render_snap("terisi.png", build_populated_sample_state(ThemeId::Terang), (1280, 1760));
        render_snap("terang.png", build_populated_sample_state(ThemeId::Terang), (1280, 1760));
        render_snap("gelap.png", build_populated_sample_state(ThemeId::Gelap), (1280, 1760));

        let mut empty_state = AppState {
            screen: crate::Screen::Page,
            active_page: NavPage::Laporan,
            theme_pref: ThemePreference::Theme(ThemeId::Terang),
            store_name: "Fotocopy Berkah Jaya".to_string(),
            ..Default::default()
        };
        empty_state
            .laporan
            .set_reference_date(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        empty_state.laporan.range_loaded_once = true;
        empty_state.laporan.range_tx_loaded = true;
        empty_state.laporan.range_report = Some(RangeReport {
                            transfer_count: 0, transfer_volume: 0, transfer_fee_total: 0,
            date_from: "2026-12-11".into(),
            date_to: "2026-12-17".into(),
            transaction_count: 0,
            revenue: 0,
            by_day: vec![],
            by_payment_method: vec![],
            by_service: vec![],
            ..Default::default()
        });
        render_snap("kosong.png", empty_state, (1280, 1200));

        let mut loading_state = AppState {
            screen: crate::Screen::Page,
            active_page: NavPage::Laporan,
            theme_pref: ThemePreference::Theme(ThemeId::Terang),
            store_name: "Fotocopy Berkah Jaya".to_string(),
            ..Default::default()
        };
        loading_state
            .laporan
            .set_reference_date(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        loading_state.laporan.range_loading = true;
        render_snap("memuat.png", loading_state, (1280, 900));

        let mut err_state = AppState {
            screen: crate::Screen::Page,
            active_page: NavPage::Laporan,
            theme_pref: ThemePreference::Theme(ThemeId::Terang),
            store_name: "Fotocopy Berkah Jaya".to_string(),
            ..Default::default()
        };
        err_state
            .laporan
            .set_reference_date(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        err_state.laporan.range_error = Some(UiError::from("database is locked".to_string()));
        render_snap("galat.png", err_state, (1280, 720));
    }

    #[test]
    #[ignore = "menghasilkan tangkapan layar headless transfer Laporan ke docs/rune-spike/transfer-riwayat-laporan"]
    fn render_transfer_laporan_screenshots() {
        let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/rune-spike/transfer-riwayat-laporan");
        std::fs::create_dir_all(&out_dir).unwrap();

        let make_state = |theme: ThemeId| {
            let mut s = build_populated_sample_state(theme);
            if let Some(rep) = s.laporan.range_report.as_mut() {
                rep.transfer_count = 14;
                rep.transfer_volume = 12_500_000;
                rep.transfer_fee_total = 65_000;
                rep.revenue += 65_000;
                rep.by_payment_method = vec![
                    Payment { method: "tunai".into(), count: 47, total: 9_490_000 },
                    Payment { method: "qris".into(), count: 24, total: 4_125_000 },
                    Payment { method: "transfer".into(), count: 11, total: 2_535_000 },
                ];
                rep.by_service.push(ServiceTotal {
                    service_id: "transfer:transfer_bank".into(),
                    name: "Admin Transfer Bank".into(),
                    qty: 9,
                    total: 45_000,
                });
                rep.by_service.push(ServiceTotal {
                    service_id: "transfer:topup_ewallet".into(),
                    name: "Admin Top Up E-Wallet".into(),
                    qty: 5,
                    total: 20_000,
                });
            }
            s
        };

        let render_snap = |name: &str, state: AppState, size: (u32, u32)| {
            let path = out_dir.join(name);
            let size_arg = format!("{}x{}", size.0, size.1);
            App::new(crate::app_spec())
                .with_state(state)
                .args([
                    "--snap".to_string(),
                    path.to_string_lossy().into_owned(),
                    "--size".to_string(),
                    size_arg,
                ])
                .run();
        };

        render_snap("laporan-terang-1280.png", make_state(ThemeId::Terang), (1280, 2650));
        render_snap("laporan-terang-700.png", make_state(ThemeId::Terang), (700, 3700));
        render_snap("laporan-gelap-1280.png", make_state(ThemeId::Gelap), (1280, 2650));
    }

    #[test]
    fn headless_laporan_interaksi_grafik_dan_strict_keys() {
        let state = build_populated_sample_state(ThemeId::Terang);
        let mut rt = Runtime::new(state, crate::view, (1280.0, 2400.0), Env::default())
            .strict_keys(true);
        rt.frame(0.0);

        // Uji BarList: "Lainnya" selalu di akhir daftar.
        let mut rows = vec![
            BarRow { label: "Lainnya".into(), value: 900_000.0 },
            BarRow { label: "Fotocopy".into(), value: 400_000.0 },
            BarRow { label: "Print".into(), value: 200_000.0 },
        ];
        let prepared = charts_view::prepare_bar_rows(&rows, 3);
        assert_eq!(prepared.last().unwrap().label, "Lainnya");
        rows.push(BarRow { label: "Scan".into(), value: 100_000.0 });
        let folded = charts_view::prepare_bar_rows(&rows, 3);
        assert_eq!(folded.last().unwrap().label, "Lainnya");
        assert_eq!(folded.last().unwrap().value, 1_000_000.0);

        // Uji TrendChart fokus keyboard & readout.
        rt.update(|_, tx| tx.focus("laporan-trend-canvas", true));
        rt.frame(0.016);
        rt.key(rune::KeyEvent::from(rune::Key::Right));
        rt.frame(0.016);
        assert_eq!(rt.state.laporan.trend_focused, Some(1));
        assert!(find_a11y_text(&rt, "12 Des 2026"));

        // Uji toggle tabel TrendChart, toggle mode Donut, dan checkbox Sembunyikan hari kosong.
        click_key(&mut rt, "laporan-trend-table-toggle");
        assert!(rt.find("laporan-trend-table").is_some());

        click_key(&mut rt, "laporan-donut-mode-opt-1");
        assert_eq!(rt.state.laporan.donut_mode, DonutMode::Category);
        click_key(&mut rt, "laporan-donut-card-view-toggle");
        assert!(rt.find("laporan-donut-table").is_some());

        click_key(&mut rt, "laporan-hide-empty-days");
        assert!(rt.state.laporan.hide_empty_days);
    }

    fn set_tx_stamp_host_local(db_path: &std::path::Path, tx_id: &str, wib_rfc3339: &str) {
        let stamp = host_local_stamp(wib_rfc3339);
        let conn = rusqlite::Connection::open(db_path).unwrap();
        conn.execute(
            "UPDATE transactions SET created_at=?1, updated_at=?1 WHERE id=?2",
            rusqlite::params![stamp, tx_id],
        )
        .unwrap();
    }

    #[test]
    fn headless_laporan_transfer_pendapatan_dan_kartu_muncul_hilang() {
        let dir = tempfile::tempdir().unwrap();
        let (app, backend) = app_with_temp_backend(dir.path(), NavPage::Kasir).unwrap();
        let db_path = dir.path().join("fotocopy.db");
        let (s1, s2, _s3) = seed_sample_services(&backend);

        // Periode aktif 7 hari (2026-12-11..=2026-12-17):
        // - 2026-12-17: layanan Print Warna 5x2000 (10.000) + 2 transfer (nominal 450.000, admin 9.500)
        //   -> total dibayar 469.500, pendapatan toko = 19.500
        let trx_today = backend
            .transaction_create(CreateInput {
                customer_name: Some("Eko".to_string()),
                note: None,
                payment_method: "tunai".to_string(),
                paid: 470_000,
                items: vec![InputItem {
                    service_id: s2.id.clone(),
                    qty: 5,
                }],
                transfers: vec![
                    TransferInput {
                        kind: "transfer_bank".to_string(),
                        amount: 300_000,
                        fee: 6_000,
                        note: Some("BRI".to_string()),
                    },
                    TransferInput {
                        kind: "bayar_tagihan".to_string(),
                        amount: 150_000,
                        fee: 3_500,
                        note: Some("PLN".to_string()),
                    },
                ],
            })
            .unwrap();
        set_tx_stamp_host_local(&db_path, &trx_today.id, "2026-12-17T06:00:00Z");

        // - 2026-12-17: transaksi transfer batal -> tidak dihitung di omzet maupun kartu transfer.
        let trx_void = backend
            .transaction_create(CreateInput {
                customer_name: Some("Batal".to_string()),
                note: None,
                payment_method: "tunai".to_string(),
                paid: 104_000,
                items: vec![],
                transfers: vec![TransferInput {
                    kind: "tarik_tunai".to_string(),
                    amount: 100_000,
                    fee: 4_000,
                    note: None,
                }],
            })
            .unwrap();
        set_tx_stamp_host_local(&db_path, &trx_void.id, "2026-12-17T07:00:00Z");
        backend
            .transaction_void(trx_void.id, Some("Batal transfer".to_string()))
            .unwrap();

        // - 2026-12-12: transaksi layanan biasa tanpa transfer (20 x 500 = 10.000).
        let trx_plain = backend
            .transaction_create(CreateInput {
                customer_name: Some("Fajar".to_string()),
                note: None,
                payment_method: "qris".to_string(),
                paid: 10_000,
                items: vec![InputItem {
                    service_id: s1.id,
                    qty: 20,
                }],
                transfers: vec![],
            })
            .unwrap();
        set_tx_stamp_host_local(&db_path, &trx_plain.id, "2026-12-12T05:00:00Z");

        // - Periode sebelumnya (2026-12-08): transfer saja (nominal 100.000, admin 2.000 -> omzet 2.000).
        let trx_prev = backend
            .transaction_create(CreateInput {
                customer_name: Some("Gina".to_string()),
                note: None,
                payment_method: "tunai".to_string(),
                paid: 102_000,
                items: vec![],
                transfers: vec![TransferInput {
                    kind: "topup_ewallet".to_string(),
                    amount: 100_000,
                    fee: 2_000,
                    note: None,
                }],
            })
            .unwrap();
        set_tx_stamp_host_local(&db_path, &trx_prev.id, "2026-12-08T05:00:00Z");

        let mut rt = app.headless_runtime((1280.0, 1800.0), Env::default());
        rt.frame(0.0);
        rt.update(|s, _| {
            s.laporan
                .set_reference_date(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        });
        rt.frame(0.016);
        click_key(&mut rt, "nav-laporan");

        wait_until(&mut rt, |s| {
            !s.laporan.range_loading && s.laporan.range_report.is_some()
        });

        // Total omzet hanya layanan + admin (10.000 + 10.000 + 9.500 = Rp 29.500), nominal tidak masuk!
        assert_eq!(find_el_text(&rt, "laporan-kpi-revenue-value"), "Rp 29.500");
        assert_eq!(find_el_text(&rt, "laporan-kpi-tx-value"), "2");
        assert_eq!(find_el_text(&rt, "laporan-kpi-basket-value"), "Rp 14.750");

        let range_rep = rt.state.laporan.range_report.as_ref().unwrap();
        assert_eq!(range_rep.revenue, 29_500);
        assert_eq!(
            range_rep
                .by_day
                .iter()
                .find(|d| d.date == "2026-12-17")
                .unwrap()
                .total,
            19_500
        );

        // Kartu Layanan Transfer muncul dan akurat.
        assert!(rt.find("laporan-transfer-card").is_some());
        assert_eq!(find_el_text(&rt, "laporan-transfer-count-value"), "2");
        assert_eq!(find_el_text(&rt, "laporan-transfer-fee-value"), "Rp 9.500");
        assert_eq!(
            find_el_text(&rt, "laporan-transfer-volume-value"),
            "Rp 450.000"
        );
        assert!(
            find_el_text(&rt, "laporan-transfer-volume-note")
                .contains("tidak dihitung sebagai pendapatan")
        );
        let a11y = rt.accessibility_json().to_string();
        assert!(a11y.contains("Admin Transfer Bank"));
        assert!(a11y.contains("Admin Bayar Tagihan"));

        // Pindah ke "Bulan lalu" (November 2026, tidak ada transfer) -> kartu transfer tersembunyi.
        click_key(&mut rt, "laporan-preset-last-month");
        wait_until(&mut rt, |s| {
            !s.laporan.range_loading
                && s.laporan
                    .range_report
                    .as_ref()
                    .is_some_and(|r| r.date_from == "2026-11-01")
        });
        assert!(rt.find("laporan-transfer-card").is_none());

        // Tab Harian (2026-12-17) -> omzet Rp 19.500 dan kartu transfer muncul.
        click_key(&mut rt, "laporan-tab-daily");
        wait_until(&mut rt, |s| {
            !s.laporan.daily_loading && s.laporan.daily_report.is_some()
        });
        assert_eq!(find_el_text(&rt, "laporan-kpi-revenue-value"), "Rp 19.500");
        assert!(rt.find("laporan-transfer-card").is_some());
        assert_eq!(find_el_text(&rt, "laporan-transfer-fee-value"), "Rp 9.500");
        assert_eq!(
            find_el_text(&rt, "laporan-transfer-volume-value"),
            "Rp 450.000"
        );

        // Tab Harian "Kemarin" (2026-12-16, tidak ada transfer) -> kartu transfer tersembunyi.
        click_key(&mut rt, "laporan-daily-yesterday");
        wait_until(&mut rt, |s| {
            !s.laporan.daily_loading
                && s.laporan
                    .daily_report
                    .as_ref()
                    .is_some_and(|r| r.date == "2026-12-16")
        });
        assert!(rt.find("laporan-transfer-card").is_none());
    }
}
