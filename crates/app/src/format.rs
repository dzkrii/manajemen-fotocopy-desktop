//! Pemformatan angka Rupiah, tanggal Bahasa Indonesia, dan label domain.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, Timelike};

const BULAN_PENDEK: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

const BULAN_PANJANG: [&str; 12] = [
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
];

const HARI_PANJANG: [&str; 7] = [
    "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceCategory {
    Fotocopy,
    Print,
    Scan,
    Jilid,
    Laminating,
    Atk,
    Lainnya,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceUnit {
    Lembar,
    Pcs,
    Jilid,
    File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentMethod {
    Tunai,
    Transfer,
    Qris,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransactionStatus {
    Selesai,
    Batal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockMovementType {
    In,
    Out,
    Adjust,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PriceTier {
    pub id: String,
    pub service_id: String,
    pub min_qty: f64,
    pub price: f64,
}

pub const SERVICE_CATEGORIES: [(ServiceCategory, &str); 7] = [
    (ServiceCategory::Fotocopy, "Fotocopy"),
    (ServiceCategory::Print, "Print"),
    (ServiceCategory::Scan, "Scan"),
    (ServiceCategory::Jilid, "Jilid"),
    (ServiceCategory::Laminating, "Laminating"),
    (ServiceCategory::Atk, "ATK"),
    (ServiceCategory::Lainnya, "Lainnya"),
];

pub const SERVICE_UNITS: [(ServiceUnit, &str); 4] = [
    (ServiceUnit::Lembar, "Lembar"),
    (ServiceUnit::Pcs, "Pcs"),
    (ServiceUnit::Jilid, "Jilid"),
    (ServiceUnit::File, "File"),
];

pub const PAYMENT_METHODS: [(PaymentMethod, &str); 3] = [
    (PaymentMethod::Tunai, "Tunai"),
    (PaymentMethod::Transfer, "Transfer"),
    (PaymentMethod::Qris, "QRIS"),
];

/// Mengelompokkan digit bilangan bulat dengan pemisah ribuan `.` ala Indonesia.
fn group_thousands_id(digits: &str) -> String {
    let len = digits.len();
    if len <= 3 {
        return digits.to_string();
    }
    let mut out = String::with_capacity(len + len / 3);
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// Pembulatan ala JavaScript `Math.round(x)` = `floor(x + 0.5)`.
fn js_round(value: f64) -> f64 {
    if value.fract() == 0.0 {
        return value;
    }
    (value + 0.5).floor()
}

fn format_id_number(value: f64, max_decimals: usize) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let factor = 10_f64.powi(max_decimals as i32);
    let rounded = js_round(value * factor) / factor;
    let normalized = if rounded == 0.0 { 0.0 } else { rounded };
    let negative = normalized.is_sign_negative() && normalized != 0.0;
    let abs = normalized.abs();

    let raw = if max_decimals == 0 {
        format!("{:.0}", abs)
    } else {
        format!("{:.*}", max_decimals, abs)
    };

    let (int_part, frac_part) = match raw.split_once('.') {
        Some((i, f)) => (i, f.trim_end_matches('0')),
        None => (raw.as_str(), ""),
    };

    let grouped = group_thousands_id(int_part);
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&grouped);
    if !frac_part.is_empty() {
        out.push(',');
        out.push_str(frac_part);
    }
    out
}

/// Format nominal Rupiah bulat ke tampilan standar Indonesia: `"Rp 12.500"`.
pub fn format_rupiah(amount: Option<f64>) -> String {
    let Some(amount) = amount.filter(|v| v.is_finite()) else {
        return "Rp 0".to_string();
    };
    let rounded = js_round(amount);
    if rounded == 0.0 {
        return "Rp 0".to_string();
    }
    if rounded < 0.0 {
        let abs_str = format!("{:.0}", rounded.abs());
        return format!("-Rp {}", group_thousands_id(&abs_str));
    }
    let abs_str = format!("{:.0}", rounded);
    format!("Rp {}", group_thousands_id(&abs_str))
}

/// Versi praktis untuk nominal integer `i64`.
pub fn format_rupiah_i64(amount: i64) -> String {
    if amount == 0 {
        return "Rp 0".to_string();
    }
    if amount < 0 {
        let abs = amount.unsigned_abs().to_string();
        return format!("-Rp {}", group_thousands_id(&abs));
    }
    format!("Rp {}", group_thousands_id(&amount.to_string()))
}

/// Format Rupiah ringkas untuk tile/grafik (`rb`, `jt`, `M`, `T`).
pub fn format_rupiah_compact(amount: Option<f64>) -> String {
    let Some(amount) = amount.filter(|v| v.is_finite()) else {
        return "Rp 0".to_string();
    };
    let abs = amount.abs();
    let sign = if amount < 0.0 { "-" } else { "" };

    if abs >= 1_000_000_000_000.0 {
        return format!(
            "{sign}Rp {} T",
            format_id_number(abs / 1_000_000_000_000.0, 1)
        );
    }
    if abs >= 1_000_000_000.0 {
        return format!("{sign}Rp {} M", format_id_number(abs / 1_000_000_000.0, 1));
    }
    if abs >= 1_000_000.0 {
        return format!("{sign}Rp {} jt", format_id_number(abs / 1_000_000.0, 1));
    }
    if abs >= 1_000.0 {
        return format!("{sign}Rp {} rb", format_id_number(abs / 1_000.0, 1));
    }
    format!("{sign}Rp {:.0}", js_round(abs))
}

/// Format kuantitas (mendukung desimal seperti stok tinta/toner).
pub fn format_qty(value: Option<f64>, max_decimals: usize) -> String {
    let Some(value) = value.filter(|v| v.is_finite()) else {
        return "0".to_string();
    };
    format_id_number(value, max_decimals)
}

pub use fotocopy_core::impor::parse_angka;

/// Angka untuk kolom isian: tanpa titik ribuan dan memakai koma desimal, sehingga selalu terbaca
/// kembali sama oleh [`parse_angka`].
pub fn format_angka(value: f64, max_decimals: usize) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let s = format!("{value:.max_decimals$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    if s == "-0" {
        "0".into()
    } else {
        s.replace('.', ",")
    }
}

/// Format ukuran file dalam satuan B, KB, MB, GB, TB.
pub fn format_bytes(bytes: Option<f64>) -> String {
    let Some(bytes) = bytes.filter(|v| v.is_finite() && *v > 0.0) else {
        return "0 B".to_string();
    };
    if bytes < 1024.0 {
        return format!("{:.0} B", js_round(bytes));
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut value = bytes / 1024.0;
    let mut idx = 0;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    let max_decimals = if value >= 100.0 { 0 } else { 1 };
    format!("{} {}", format_id_number(value, max_decimals), UNITS[idx])
}

/// Mengembalikan tanggal lokal `YYYY-MM-DD` tanpa pergeseran UTC.
pub fn today_local_iso(base_date: Option<NaiveDate>) -> String {
    let date = base_date.unwrap_or_else(|| Local::now().date_naive());
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

pub fn offset_local_iso_from(base_date: NaiveDate, days_offset: i64) -> String {
    let date = base_date + Duration::days(days_offset);
    today_local_iso(Some(date))
}

pub fn offset_local_iso(days_offset: i64) -> String {
    offset_local_iso_from(Local::now().date_naive(), days_offset)
}

/// Mengubah timestamp ISO-8601 (UTC atau offset) menjadi tanggal lokal `YYYY-MM-DD`.
pub fn to_local_date_iso(iso_string: &str) -> String {
    let Ok(dt) = DateTime::parse_from_rfc3339(iso_string) else {
        return String::new();
    };
    let local = dt.with_timezone(&Local);
    today_local_iso(Some(local.date_naive()))
}

/// Mem-parse string `YYYY-MM-DD` secara ketat, menolak tanggal tidak valid seperti `2026-02-30`.
pub fn parse_local_ymd(ymd: &str) -> Option<NaiveDate> {
    let bytes = ymd.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return None;
    }
    let y: i32 = ymd[0..4].parse().ok()?;
    let m: u32 = ymd[5..7].parse().ok()?;
    let d: u32 = ymd[8..10].parse().ok()?;
    NaiveDate::from_ymd_opt(y, m, d)
}

/// Selisih hari kalender inklusif antara dua tanggal `YYYY-MM-DD`.
pub fn diff_days_inclusive(date_from: &str, date_to: &str) -> Option<i64> {
    let start = parse_local_ymd(date_from)?;
    let end = parse_local_ymd(date_to)?;
    Some((end - start).num_days() + 1)
}

/// Menghasilkan daftar semua tanggal `YYYY-MM-DD` dari `date_from` hingga `date_to` inklusif.
pub fn each_date_in_range(date_from: &str, date_to: &str) -> Vec<String> {
    let (Some(start), Some(end)) = (parse_local_ymd(date_from), parse_local_ymd(date_to)) else {
        return Vec::new();
    };
    if start > end {
        return Vec::new();
    }
    let mut dates = Vec::new();
    let mut cursor = start;
    while cursor <= end {
        dates.push(today_local_iso(Some(cursor)));
        cursor += Duration::days(1);
    }
    dates
}

/// Rentang tanggal lokal `YYYY-MM-DD` untuk bulan ini (`months_offset = 0`) atau bulan sebelumnya.
pub fn month_range_local_iso(months_offset: i32, base_date: Option<NaiveDate>) -> (String, String) {
    let base = base_date.unwrap_or_else(|| Local::now().date_naive());
    let total_months = base.year() * 12 + (base.month0() as i32) + months_offset;
    let target_year = total_months.div_euclid(12);
    let target_month0 = total_months.rem_euclid(12) as u32;
    let start = NaiveDate::from_ymd_opt(target_year, target_month0 + 1, 1).expect("valid start");

    let end = if months_offset == 0 {
        base
    } else {
        let next_total = total_months + 1;
        let next_year = next_total.div_euclid(12);
        let next_month0 = next_total.rem_euclid(12) as u32;
        let next_start =
            NaiveDate::from_ymd_opt(next_year, next_month0 + 1, 1).expect("valid next");
        next_start - Duration::days(1)
    };

    (today_local_iso(Some(start)), today_local_iso(Some(end)))
}

enum ParsedInput {
    DateOnly(NaiveDate),
    LocalDateTime(DateTime<Local>),
}

fn parse_date_safe(input: &str) -> Option<ParsedInput> {
    if input.is_empty() {
        return None;
    }
    if input.len() == 10 && !input.contains('T') {
        return parse_local_ymd(input).map(ParsedInput::DateOnly);
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(input) {
        return Some(ParsedInput::LocalDateTime(dt.with_timezone(&Local)));
    }
    if let Ok(ndt) = NaiveDateTime::parse_from_str(input, "%Y-%m-%dT%H:%M:%S")
        && let Some(local) = ndt.and_local_timezone(Local).single()
    {
        return Some(ParsedInput::LocalDateTime(local));
    }
    None
}

fn date_parts(parsed: &ParsedInput) -> (NaiveDate, u32, u32) {
    match parsed {
        ParsedInput::DateOnly(d) => (*d, 0, 0),
        ParsedInput::LocalDateTime(dt) => (dt.date_naive(), dt.hour(), dt.minute()),
    }
}

pub fn format_date_short(input: &str) -> String {
    let Some(parsed) = parse_date_safe(input) else {
        return "-".to_string();
    };
    let (d, _, _) = date_parts(&parsed);
    let month = BULAN_PENDEK[d.month0() as usize];
    format!("{} {} {}", d.day(), month, d.year())
}

pub fn format_date_long(input: &str) -> String {
    let Some(parsed) = parse_date_safe(input) else {
        return "-".to_string();
    };
    let (d, _, _) = date_parts(&parsed);
    let weekday = HARI_PANJANG[d.weekday().num_days_from_monday() as usize];
    let month = BULAN_PANJANG[d.month0() as usize];
    format!("{}, {} {} {}", weekday, d.day(), month, d.year())
}

pub fn format_time(input: &str) -> String {
    let Some(parsed) = parse_date_safe(input) else {
        return "-".to_string();
    };
    let (_, hour, minute) = date_parts(&parsed);
    format!("{:02}.{:02}", hour, minute)
}

pub fn format_date_time(input: &str) -> String {
    let Some(parsed) = parse_date_safe(input) else {
        return "-".to_string();
    };
    let (d, hour, minute) = date_parts(&parsed);
    let month = BULAN_PENDEK[d.month0() as usize];
    format!(
        "{} {} {}, {:02}.{:02}",
        d.day(),
        month,
        d.year(),
        hour,
        minute
    )
}

fn format_relative_unit(
    diff: i64,
    singular_past: &str,
    singular_future: &str,
    unit: &str,
) -> String {
    if diff == -1 && !singular_past.is_empty() {
        return singular_past.to_string();
    }
    if diff == 1 && !singular_future.is_empty() {
        return singular_future.to_string();
    }
    if diff < 0 {
        format!("{} {} yang lalu", diff.abs(), unit)
    } else {
        format!("dalam {} {}", diff, unit)
    }
}

pub fn format_relative_time(input: &str, now: Option<DateTime<Local>>) -> String {
    let Some(parsed) = parse_date_safe(input) else {
        return "-".to_string();
    };
    let target = match parsed {
        ParsedInput::DateOnly(d) => match d
            .and_hms_opt(0, 0, 0)
            .and_then(|ndt| ndt.and_local_timezone(Local).single())
        {
            Some(dt) => dt,
            None => return "-".to_string(),
        },
        ParsedInput::LocalDateTime(dt) => dt,
    };
    let ref_now = now.unwrap_or_else(Local::now);
    let diff_seconds =
        js_round((target.timestamp_millis() - ref_now.timestamp_millis()) as f64 / 1000.0) as i64;
    if diff_seconds.abs() < 45 {
        return "baru saja".to_string();
    }
    let diff_minutes = js_round(diff_seconds as f64 / 60.0) as i64;
    if diff_minutes.abs() < 60 {
        return format_relative_unit(diff_minutes, "", "", "menit");
    }
    let diff_hours = js_round(diff_minutes as f64 / 60.0) as i64;
    if diff_hours.abs() < 24 {
        return format_relative_unit(diff_hours, "", "", "jam");
    }
    let diff_days = js_round(diff_hours as f64 / 24.0) as i64;
    if diff_days.abs() < 30 {
        return format_relative_unit(diff_days, "kemarin", "besok", "hari");
    }
    let diff_months = js_round(diff_days as f64 / 30.0) as i64;
    if diff_months.abs() < 12 {
        return format_relative_unit(diff_months, "bulan lalu", "bulan depan", "bulan");
    }
    let diff_years = js_round(diff_days as f64 / 365.0) as i64;
    format_relative_unit(diff_years, "tahun lalu", "tahun depan", "tahun")
}

pub fn category_label(category: ServiceCategory) -> &'static str {
    SERVICE_CATEGORIES
        .iter()
        .find(|(c, _)| *c == category)
        .map(|(_, label)| *label)
        .unwrap_or("Lainnya")
}

pub fn unit_label(unit: &str) -> &str {
    match unit {
        "lembar" => "Lembar",
        "pcs" => "Pcs",
        "jilid" => "Jilid",
        "file" => "File",
        other => other,
    }
}

pub fn payment_method_label(method: PaymentMethod) -> &'static str {
    PAYMENT_METHODS
        .iter()
        .find(|(m, _)| *m == method)
        .map(|(_, label)| *label)
        .unwrap_or("Tunai")
}

pub fn status_label(status: TransactionStatus) -> &'static str {
    match status {
        TransactionStatus::Selesai => "Selesai",
        TransactionStatus::Batal => "Batal",
    }
}

pub fn movement_type_label(movement: StockMovementType) -> &'static str {
    match movement {
        StockMovementType::In => "Masuk",
        StockMovementType::Out => "Keluar",
        StockMovementType::Adjust => "Koreksi",
    }
}

/// Menentukan harga satuan efektif dari tier dengan `min_qty <= qty` terbesar.
pub fn resolve_effective_unit_price<'a>(
    base_price: f64,
    tiers: &'a [PriceTier],
    qty: f64,
) -> (f64, Option<&'a PriceTier>) {
    if tiers.is_empty() || qty <= 0.0 {
        return (base_price, None);
    }

    let mut best_tier: Option<&'a PriceTier> = None;
    for tier in tiers {
        if tier.min_qty <= qty && best_tier.is_none_or(|current| tier.min_qty > current.min_qty) {
            best_tier = Some(tier);
        }
    }

    let unit_price = best_tier.map_or(base_price, |t| t.price);
    (unit_price, best_tier)
}

pub fn extract_error_message(message: Option<&str>) -> String {
    match message {
        Some(msg) if !msg.trim().is_empty() => msg.to_string(),
        _ => "Terjadi kesalahan yang tidak diketahui.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn is_rupiah_shape(s: &str) -> bool {
        let rest = s.strip_prefix('-').unwrap_or(s);
        let Some(num) = rest.strip_prefix("Rp ") else {
            return false;
        };
        let mut parts = num.split('.');
        let Some(first) = parts.next() else {
            return false;
        };
        if first.is_empty() || first.len() > 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        parts.all(|p| p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()))
    }

    #[test]
    fn format_rupiah_zero_and_small_integers() {
        assert_eq!(format_rupiah(Some(0.0)), "Rp 0");
        assert_eq!(format_rupiah(Some(500.0)), "Rp 500");
        assert_eq!(format_rupiah(Some(999.0)), "Rp 999");
    }

    #[test]
    fn format_rupiah_thousands_and_millions() {
        assert_eq!(format_rupiah(Some(1000.0)), "Rp 1.000");
        assert_eq!(format_rupiah(Some(12500.0)), "Rp 12.500");
        assert_eq!(format_rupiah(Some(1_250_000.0)), "Rp 1.250.000");
        assert_eq!(format_rupiah(Some(25_750_000.0)), "Rp 25.750.000");
    }

    #[test]
    fn format_rupiah_negative_numbers() {
        assert_eq!(format_rupiah(Some(-500.0)), "-Rp 500");
        assert_eq!(format_rupiah(Some(-12500.0)), "-Rp 12.500");
        assert_eq!(format_rupiah(Some(-1_250_000.0)), "-Rp 1.250.000");
    }

    #[test]
    fn format_rupiah_rounds_fractions_and_normalizes_negative_zero() {
        assert_eq!(format_rupiah(Some(1250.4)), "Rp 1.250");
        assert_eq!(format_rupiah(Some(1250.6)), "Rp 1.251");
        assert_eq!(format_rupiah(Some(-1250.6)), "-Rp 1.251");
        assert_eq!(format_rupiah(Some(-0.0)), "Rp 0");
        assert_eq!(format_rupiah(Some(-0.1)), "Rp 0");
        assert_eq!(format_rupiah(Some(-0.5)), "Rp 0");
        assert_eq!(format_rupiah(Some(-0.6)), "-Rp 1");
    }

    #[test]
    fn format_rupiah_large_and_non_finite() {
        assert_eq!(
            format_rupiah(Some(1_000_000_000_000.0)),
            "Rp 1.000.000.000.000"
        );
        assert_eq!(
            format_rupiah(Some(9_007_199_254_740_991.0)),
            "Rp 9.007.199.254.740.991"
        );
        assert_eq!(format_rupiah_i64(25_750_000), "Rp 25.750.000");
        assert_eq!(format_rupiah_i64(-12_500), "-Rp 12.500");
        assert_eq!(format_rupiah(None), "Rp 0");
        assert_eq!(format_rupiah(Some(f64::NAN)), "Rp 0");
        assert_eq!(format_rupiah(Some(f64::INFINITY)), "Rp 0");
        assert_eq!(format_rupiah(Some(f64::NEG_INFINITY)), "Rp 0");

        let samples = [
            Some(0.0),
            Some(1.0),
            Some(500.0),
            Some(12500.0),
            Some(1_500_000.0),
            Some(1_000_000_000.0),
            Some(-1.0),
            Some(-15000.0),
            None,
        ];
        for sample in samples {
            assert!(is_rupiah_shape(&format_rupiah(sample)));
        }
    }

    #[test]
    fn format_rupiah_compact_units() {
        assert_eq!(format_rupiah_compact(None), "Rp 0");
        assert_eq!(format_rupiah_compact(Some(500.0)), "Rp 500");
        assert_eq!(format_rupiah_compact(Some(12_500.0)), "Rp 12,5 rb");
        assert_eq!(format_rupiah_compact(Some(2_500_000.0)), "Rp 2,5 jt");
        assert_eq!(format_rupiah_compact(Some(-1_200_000_000.0)), "-Rp 1,2 M");
        assert_eq!(format_rupiah_compact(Some(3_000_000_000_000.0)), "Rp 3 T");
    }

    #[test]
    fn format_qty_and_bytes_indonesian() {
        assert_eq!(format_qty(Some(0.0), 3), "0");
        assert_eq!(format_qty(None, 3), "0");
        assert_eq!(format_qty(Some(f64::NAN), 3), "0");
        assert_eq!(format_qty(Some(2400.0), 3), "2.400");
        assert_eq!(format_qty(Some(1.5), 3), "1,5");
        assert_eq!(format_qty(Some(0.1234), 3), "0,123");
        assert_eq!(format_qty(Some(1.25), 1), "1,3");

        assert_eq!(format_bytes(None), "0 B");
        assert_eq!(format_bytes(Some(512.0)), "512 B");
        assert_eq!(format_bytes(Some(1536.0)), "1,5 KB");
        assert_eq!(format_bytes(Some(104_857_600.0)), "100 MB");
    }

    #[test]
    fn local_iso_date_helpers() {
        let dec6 = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        assert_eq!(today_local_iso(Some(dec6)), "2026-12-06");
        assert_eq!(offset_local_iso_from(dec6, -1), "2026-12-05");
        assert_eq!(offset_local_iso_from(dec6, 1), "2026-12-07");

        let dec1 = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert_eq!(today_local_iso(Some(dec1)), "2026-12-01");
        assert_eq!(offset_local_iso_from(dec1, -1), "2026-11-30");

        let local_late = Local.with_ymd_and_hms(2026, 12, 6, 23, 50, 0).unwrap();
        assert_eq!(to_local_date_iso(&local_late.to_rfc3339()), "2026-12-06");
        assert_eq!(to_local_date_iso("not-a-date"), "");
        assert_eq!(to_local_date_iso(""), "");

        assert_eq!(diff_days_inclusive("2026-12-01", "2026-12-06"), Some(6));
        assert_eq!(
            each_date_in_range("2026-11-29", "2026-12-01"),
            vec!["2026-11-29", "2026-11-30", "2026-12-01"]
        );
        assert_eq!(
            month_range_local_iso(0, Some(dec6)),
            ("2026-12-01".to_string(), "2026-12-06".to_string())
        );
        assert_eq!(
            month_range_local_iso(-1, Some(dec6)),
            ("2026-11-01".to_string(), "2026-11-30".to_string())
        );
    }

    #[test]
    fn indonesian_date_time_formatting_and_validation() {
        assert_eq!(format_date_short("2026-12-06"), "6 Des 2026");
        assert_eq!(format_date_short("2026-01-15"), "15 Jan 2026");
        assert_eq!(format_date_long("2026-12-06"), "Minggu, 6 Desember 2026");
        assert_eq!(format_date_long("2026-08-17"), "Senin, 17 Agustus 2026");
        assert_eq!(format_date_short("2024-02-29"), "29 Feb 2024");
        assert_eq!(format_date_long("2024-02-29"), "Kamis, 29 Februari 2024");

        let local_dt = Local.with_ymd_and_hms(2026, 12, 6, 14, 5, 0).unwrap();
        let iso = local_dt.to_rfc3339();
        assert_eq!(format_time(&iso), "14.05");
        assert_eq!(format_date_time(&iso), "6 Des 2026, 14.05");

        assert!(parse_local_ymd("2026-12-06").is_some());
        assert!(parse_local_ymd("2024-02-29").is_some());
        assert!(parse_local_ymd("2000-02-29").is_some());
        assert!(parse_local_ymd("2026-02-29").is_none());
        assert!(parse_local_ymd("1900-02-29").is_none());

        for bad in [
            "",
            "invalid-date",
            "31-12-2026",
            "2026/13/40",
            "2026-13-45T00:00:00Z",
            "2026-99-99",
            "2026-13-01",
            "2026-00-10",
            "2026-01-32",
            "2026-01-00",
            "2026-02-30",
            "2026-02-29",
            "1900-02-29",
        ] {
            assert!(parse_local_ymd(bad).is_none());
            assert_eq!(format_date_short(bad), "-");
            assert_eq!(format_date_long(bad), "-");
            assert_eq!(format_time(bad), "-");
            assert_eq!(format_date_time(bad), "-");
        }
    }

    #[test]
    fn resolve_effective_unit_price_selects_best_tier() {
        let make_tier = |min_qty: f64, price: f64| PriceTier {
            id: format!("t-{min_qty}"),
            service_id: "srv-1".to_string(),
            min_qty,
            price,
        };
        let tier50 = make_tier(50.0, 250.0);
        let tier200 = make_tier(200.0, 200.0);
        let tier100 = make_tier(100.0, 225.0);
        let tiers = vec![tier200.clone(), tier50.clone(), tier100.clone()];

        assert_eq!(
            resolve_effective_unit_price(300.0, &[], 100.0),
            (300.0, None)
        );
        assert_eq!(
            resolve_effective_unit_price(300.0, &tiers, 0.0),
            (300.0, None)
        );
        assert_eq!(
            resolve_effective_unit_price(300.0, &tiers, -5.0),
            (300.0, None)
        );
        assert_eq!(
            resolve_effective_unit_price(300.0, &tiers, 49.0),
            (300.0, None)
        );
        assert_eq!(
            resolve_effective_unit_price(300.0, &tiers, 50.0),
            (250.0, Some(&tier50))
        );
        assert_eq!(
            resolve_effective_unit_price(300.0, &tiers, 99.0),
            (250.0, Some(&tier50))
        );
        assert_eq!(
            resolve_effective_unit_price(300.0, &tiers, 100.0),
            (225.0, Some(&tier100))
        );
        assert_eq!(
            resolve_effective_unit_price(300.0, &tiers, 200.0),
            (200.0, Some(&tier200))
        );
        assert_eq!(
            resolve_effective_unit_price(300.0, &tiers, 500.0),
            (200.0, Some(&tier200))
        );
    }

    #[test]
    fn labels_and_relative_time_indonesian() {
        assert_eq!(category_label(ServiceCategory::Fotocopy), "Fotocopy");
        assert_eq!(category_label(ServiceCategory::Atk), "ATK");
        assert_eq!(unit_label("lembar"), "Lembar");
        assert_eq!(unit_label("rim"), "rim");
        assert_eq!(payment_method_label(PaymentMethod::Tunai), "Tunai");
        assert_eq!(payment_method_label(PaymentMethod::Qris), "QRIS");
        assert_eq!(status_label(TransactionStatus::Selesai), "Selesai");
        assert_eq!(status_label(TransactionStatus::Batal), "Batal");
        assert_eq!(movement_type_label(StockMovementType::In), "Masuk");
        assert_eq!(movement_type_label(StockMovementType::Out), "Keluar");
        assert_eq!(movement_type_label(StockMovementType::Adjust), "Koreksi");

        assert_eq!(extract_error_message(Some("Stok habis")), "Stok habis");
        assert_eq!(
            extract_error_message(Some("   ")),
            "Terjadi kesalahan yang tidak diketahui."
        );
        assert_eq!(
            extract_error_message(None),
            "Terjadi kesalahan yang tidak diketahui."
        );

        let base = Local.with_ymd_and_hms(2026, 12, 6, 12, 0, 0).unwrap();
        assert_eq!(
            format_relative_time(&(base - Duration::seconds(10)).to_rfc3339(), Some(base)),
            "baru saja"
        );
        assert_eq!(
            format_relative_time(&(base - Duration::minutes(5)).to_rfc3339(), Some(base)),
            "5 menit yang lalu"
        );
        assert_eq!(
            format_relative_time(&(base - Duration::hours(2)).to_rfc3339(), Some(base)),
            "2 jam yang lalu"
        );
        assert_eq!(
            format_relative_time(&(base - Duration::days(1)).to_rfc3339(), Some(base)),
            "kemarin"
        );
        assert_eq!(
            format_relative_time(&(base + Duration::days(3)).to_rfc3339(), Some(base)),
            "dalam 3 hari"
        );
        assert_eq!(format_relative_time("not-a-date", Some(base)), "-");
    }

    #[test]
    fn angka_isian_terbaca_kembali_sama() {
        for v in [0.0, 0.125, 1.125, 5_000.0, 1_234.567, 94.5] {
            assert_eq!(parse_angka(&format_angka(v, 9)), Some(v));
        }
        assert_eq!(parse_angka("50.000"), Some(50_000.0));
        assert_eq!(format_angka(1.125, 9), "1,125");
    }
}
