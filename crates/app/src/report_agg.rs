//! Agregasi laporan yang tidak bergantung pada zona waktu mesin.
use crate::format::{each_date_in_range, parse_local_ymd};
use chrono::{DateTime, Datelike, Duration, FixedOffset, Timelike};
use fotocopy_core::{
    reports::{DayTotal, ServiceTotal},
    services::Service,
    transactions::Transaction,
};
use std::collections::HashMap;

pub fn previous_range(from: &str, to: &str) -> (String, String) {
    let (Some(start), Some(end)) = (parse_local_ymd(from), parse_local_ymd(to)) else {
        return (String::new(), String::new());
    };
    let span = (end - start).num_days() + 1;
    if span < 1 {
        return (String::new(), String::new());
    }
    let (Some(a), Some(b)) = (
        start.checked_sub_signed(Duration::days(span)),
        start.pred_opt(),
    ) else {
        return (String::new(), String::new());
    };
    (a.to_string(), b.to_string())
}
#[derive(Debug, PartialEq)]
pub struct Delta {
    pub abs: f64,
    pub pct: Option<f64>,
}
pub fn delta(current: f64, previous: f64) -> Delta {
    if !current.is_finite() || !previous.is_finite() {
        return Delta {
            abs: 0.0,
            pct: None,
        };
    }
    let abs = current - previous;
    Delta {
        abs: if abs == 0.0 { 0.0 } else { abs },
        pct: if previous == 0.0 {
            None
        } else {
            Some(if abs == 0.0 {
                0.0
            } else {
                abs / previous.abs() * 100.0
            })
        },
    }
}
#[derive(Debug, PartialEq)]
pub struct CategoryTotal {
    pub category: String,
    pub qty: i64,
    pub total: i64,
}
pub fn by_category(items: &[ServiceTotal], services: &[Service]) -> Vec<CategoryTotal> {
    let lookup: HashMap<_, _> = services
        .iter()
        .map(|s| (s.id.as_str(), s.category.as_str()))
        .collect();
    let mut groups: HashMap<&str, (i64, i64)> = HashMap::new();
    for i in items {
        let category = if i.service_id.starts_with("transfer:") {
            "transfer"
        } else {
            lookup
                .get(i.service_id.as_str())
                .copied()
                .unwrap_or("lainnya")
        };
        let e = groups.entry(category).or_default();
        e.0 += i.qty;
        e.1 += i.total;
    }
    let mut rows: Vec<_> = groups
        .into_iter()
        .map(|(category, (qty, total))| CategoryTotal {
            category: category.into(),
            qty,
            total,
        })
        .collect();
    rows.sort_by(|a, b| {
        (a.category == "lainnya")
            .cmp(&(b.category == "lainnya"))
            .then(b.total.cmp(&a.total))
            .then(b.qty.cmp(&a.qty))
            .then(a.category.cmp(&b.category))
    });
    rows
}
/// Mengembalikan pendapatan toko dari satu transaksi (`total - pass_through`).
pub fn transaction_revenue(tx: &Transaction) -> i64 {
    tx.total.saturating_sub(tx.pass_through)
}

/// Menjumlahkan pendapatan toko (`total - pass_through`) dari transaksi berstatus `"selesai"`.
pub fn completed_revenue(txs: &[Transaction]) -> i64 {
    txs.iter()
        .filter(|tx| tx.status == "selesai")
        .fold(0_i64, |acc, tx| acc.saturating_add(transaction_revenue(tx)))
}

/// Transaksi core sudah difilter dari baris yang dihapus oleh backend.
pub fn hour_weekday_matrix(txs: &[Transaction]) -> [[usize; 24]; 7] {
    let mut matrix = [[0; 24]; 7];
    let wib = FixedOffset::east_opt(7 * 3600).expect("offset WIB valid");
    for tx in txs {
        if tx.status == "batal" {
            continue;
        }
        if let Ok(dt) = DateTime::parse_from_rfc3339(&tx.created_at) {
            let dt = dt.with_timezone(&wib);
            matrix[dt.weekday().num_days_from_monday() as usize][dt.hour() as usize] += 1;
        }
    }
    matrix
}
#[derive(Debug, PartialEq)]
pub struct CancelStats {
    pub total: usize,
    pub cancelled: usize,
    pub rate: f64,
}
/// Input berasal dari backend yang sudah mengecualikan transaksi terhapus.
pub fn cancel_stats(txs: &[Transaction]) -> CancelStats {
    let total = txs.len();
    let cancelled = txs.iter().filter(|t| t.status == "batal").count();
    CancelStats {
        total,
        cancelled,
        rate: if total == 0 {
            0.0
        } else {
            cancelled as f64 / total as f64
        },
    }
}
pub fn average_basket(total: f64, count: f64) -> f64 {
    if !total.is_finite() || !count.is_finite() || count <= 0.0 {
        0.0
    } else {
        let v = total / count;
        if v == 0.0 { 0.0 } else { v }
    }
}
pub fn moving_average(values: &[f64], window: f64) -> Vec<Option<f64>> {
    if !window.is_finite() || window < 1.0 {
        return vec![None; values.len()];
    }
    let n = window.floor() as usize;
    let mut sum = 0.0;
    let mut invalid = 0usize;
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            if v.is_finite() {
                sum += v
            } else {
                invalid += 1
            }
            if i >= n {
                let old = values[i - n];
                if old.is_finite() {
                    sum -= old
                } else {
                    invalid -= 1
                }
            }
            if i + 1 >= n && invalid == 0 {
                let x = sum / n as f64;
                Some(if x == 0.0 { 0.0 } else { x })
            } else {
                None
            }
        })
        .collect()
}
#[derive(Clone, Debug, PartialEq)]
pub struct LabelValue {
    pub label: String,
    pub value: f64,
}
pub fn top_n_with_others(rows: &[LabelValue], n: f64) -> Vec<LabelValue> {
    let n = if n.is_finite() {
        n.floor().max(0.0) as usize
    } else {
        0
    };
    let mut sorted = rows.to_vec();
    sorted.sort_by(|a, b| {
        b.value
            .partial_cmp(&a.value)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if n >= sorted.len() {
        sorted.sort_by_key(|row| row.label == "Lainnya");
        return sorted;
    }
    let rest = sorted.split_off(n);
    let total: f64 = rest
        .iter()
        .filter(|r| r.value.is_finite())
        .map(|r| r.value)
        .sum();
    if total != 0.0 {
        if let Some(other) = sorted.iter_mut().find(|r| r.label == "Lainnya") {
            other.value += total
        } else {
            sorted.push(LabelValue {
                label: "Lainnya".into(),
                value: total,
            })
        }
    }
    sorted.sort_by_key(|row| row.label == "Lainnya");
    sorted
}
pub fn fill_days(days: &[DayTotal], from: &str, to: &str) -> Vec<DayTotal> {
    let mut map: HashMap<&str, (i64, i64, i64)> = HashMap::new();
    for d in days {
        let e = map.entry(&d.date).or_default();
        e.0 += d.count;
        e.1 += d.total;
        e.2 += d.cost;
    }
    each_date_in_range(from, to)
        .into_iter()
        .map(|date| {
            let (count, total, cost) = map.get(date.as_str()).copied().unwrap_or_default();
            DayTotal {
                date,
                count,
                total,
                cost,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fotocopy_core::transactions::{Filter, transactions_list_db};
    fn service(id: &str, name: &str, category: &str) -> Service {
        Service {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            unit: "lembar".into(),
            price: 500,
            active: true,
            created_at: "2026-12-01T00:00:00.000Z".into(),
            updated_at: "2026-12-01T00:00:00.000Z".into(),
            tiers: vec![],
            stock_usage: vec![],
        }
    }
    fn services() -> Vec<Service> {
        vec![
            service("s1", "Fotocopy A4", "fotocopy"),
            service("s2", "Fotocopy F4", "fotocopy"),
            service("s3", "Print Warna", "print"),
            service("s4", "Jasa Lain", "lainnya"),
        ]
    }
    fn item(id: &str, qty: i64, total: i64) -> ServiceTotal {
        ServiceTotal {
            service_id: id.into(),
            name: String::new(),
            qty,
            total,
        }
    }
    fn tx(id: &str, stamp: &str, status: &str) -> Transaction {
        Transaction {
            pass_through: 0,
            transfers: None,
            id: id.into(),
            number: format!("TRX-{id}"),
            total: 10000,
            paid: 10000,
            change: 0,
            payment_method: "tunai".into(),
            customer_name: None,
            note: None,
            status: status.into(),
            created_at: stamp.into(),
            updated_at: stamp.into(),
            items: None,
        }
    }
    fn queried(txs: &[Transaction], deleted: &[&str]) -> Vec<Transaction> {
        let c = rusqlite::Connection::open_in_memory().unwrap();
        fotocopy_core::db::initialize(&c).unwrap();
        for t in txs {
            c.execute("INSERT INTO transactions (id,number,total,paid,\"change\",payment_method,status,created_at,updated_at,deleted_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",rusqlite::params![t.id,t.number,t.total,t.paid,t.change,t.payment_method,t.status,t.created_at,t.updated_at,if deleted.contains(&t.id.as_str()) {Some("2026-12-01T00:00:00Z")} else {None}]).unwrap();
        }
        transactions_list_db(
            &c,
            Filter {
                date_from: None,
                date_to: None,
                status: None,
                limit: None,
            },
        )
        .unwrap()
    }
    fn label(label: &str, value: f64) -> LabelValue {
        LabelValue {
            label: label.into(),
            value,
        }
    }
    fn day(date: &str, count: i64, total: i64) -> DayTotal {
        DayTotal {
            date: date.into(),
            count,
            total,
            ..Default::default()
        }
    }
    fn days_vec(days: Vec<DayTotal>) -> Vec<(String, i64, i64)> {
        days.into_iter()
            .map(|d| (d.date, d.count, d.total))
            .collect()
    }
    fn expected_days(days: &[(&str, i64, i64)]) -> Vec<(String, i64, i64)> {
        days.iter()
            .map(|(d, c, t)| (d.to_string(), *c, *t))
            .collect()
    }

    // TS: "handles a single day and multi-day range within the same month"
    #[test]
    fn previous_single_and_multi_day() {
        assert_eq!(
            previous_range("2026-05-10", "2026-05-10"),
            ("2026-05-09".into(), "2026-05-09".into())
        );
        assert_eq!(
            previous_range("2026-05-10", "2026-05-16"),
            ("2026-05-03".into(), "2026-05-09".into())
        );
    }
    // TS: "crosses month, leap-year February, and year boundaries accurately"
    #[test]
    fn previous_month_leap_year_boundaries() {
        for (a, b, c, d) in [
            ("2026-03-01", "2026-03-07", "2026-02-22", "2026-02-28"),
            ("2026-03-01", "2026-03-31", "2026-01-29", "2026-02-28"),
            ("2024-03-01", "2024-03-01", "2024-02-29", "2024-02-29"),
            ("2024-03-01", "2024-03-31", "2024-01-30", "2024-02-29"),
            ("2026-01-01", "2026-01-01", "2025-12-31", "2025-12-31"),
            ("2026-01-01", "2026-01-07", "2025-12-25", "2025-12-31"),
        ] {
            assert_eq!(previous_range(a, b), (c.into(), d.into()));
        }
    }
    // TS: "returns empty bounds for empty/reversed or invalid ranges"
    #[test]
    fn previous_empty_reversed_invalid() {
        for (a, b) in [
            ("2026-05-10", "2026-05-05"),
            ("", ""),
            ("2026-02-30", "2026-03-01"),
        ] {
            assert_eq!(previous_range(a, b), ("".into(), "".into()));
        }
    }
    // TS: "computes positive, negative, and zero deltas"
    #[test]
    fn delta_positive_negative_zero() {
        for (a, b, abs, pct) in [
            (150., 100., 50., 50.),
            (75., 100., -25., -25.),
            (100., 100., 0., 0.),
            (0., 100., -100., -100.),
        ] {
            assert_eq!(
                delta(a, b),
                Delta {
                    abs,
                    pct: Some(pct)
                }
            );
        }
    }
    // TS: "returns pct as null when previous is 0"
    #[test]
    fn delta_previous_zero() {
        for a in [250000., 0., -100.] {
            assert_eq!(delta(a, 0.), Delta { abs: a, pct: None });
        }
    }
    // TS: "guards against non-finite inputs"
    #[test]
    fn delta_non_finite() {
        for (a, b) in [(f64::NAN, 100.), (100., f64::INFINITY)] {
            assert_eq!(delta(a, b), Delta { abs: 0., pct: None });
        }
    }
    // TS: "returns empty array for empty items"
    #[test]
    fn category_empty_items() {
        assert!(by_category(&[], &services()).is_empty());
    }
    // TS: "aggregates qty and total by category and sorts descending by total"
    #[test]
    fn category_aggregate_sort() {
        assert_eq!(
            by_category(
                &[
                    item("s1", 100, 25000),
                    item("s3", 20, 40000),
                    item("s2", 50, 17500)
                ],
                &services()
            ),
            vec![
                CategoryTotal {
                    category: "fotocopy".into(),
                    qty: 150,
                    total: 42500
                },
                CategoryTotal {
                    category: "print".into(),
                    qty: 20,
                    total: 40000
                }
            ]
        );
    }
    // TS: "folds unknown serviceId into 'lainnya' and merges with existing 'lainnya' category"
    #[test]
    fn category_unknown_merges_lainnya() {
        assert_eq!(
            by_category(
                &[item("s4", 2, 6000), item("deleted-srv", 3, 9000)],
                &services()
            ),
            vec![CategoryTotal {
                category: "lainnya".into(),
                qty: 5,
                total: 15000
            }]
        );
    }
    // TS: "returns a 7x24 zero matrix for empty transactions"
    #[test]
    fn matrix_empty() {
        assert_eq!(hour_weekday_matrix(&[]), [[0; 24]; 7]);
    }
    // TS: "converts UTC RFC3339 timestamps into WIB (UTC+7) weekday (0=Senin..6=Minggu) and hour"
    #[test]
    fn matrix_wib_weekdays_hours() {
        let txs = [
            tx("sun-late", "2026-12-06T16:59:59Z", "selesai"),
            tx("mon-midnight", "2026-12-06T17:00:00Z", "selesai"),
            tx("tue-early", "2026-12-07T18:30:00.123Z", "selesai"),
            tx("fri-afternoon", "2026-12-11T14:20:00+07:00", "selesai"),
            tx("fri-afternoon-2", "2026-12-11T07:45:00Z", "selesai"),
        ];
        let m = hour_weekday_matrix(&txs);
        assert_eq!((m[6][23], m[0][0], m[1][1], m[4][14]), (1, 1, 1, 2));
        assert_eq!(m.iter().flatten().sum::<usize>(), 5);
    }
    // TS: "ignores cancelled, soft-deleted, and invalid-timestamp transactions"
    #[test]
    fn matrix_ignores_cancelled_deleted_invalid() {
        let txs = [
            tx("ok", "2026-12-07T02:00:00Z", "selesai"),
            tx("void", "2026-12-07T02:00:00Z", "batal"),
            tx("deleted", "2026-12-07T02:00:00Z", "selesai"),
            tx("bad-ts", "not-a-timestamp", "selesai"),
        ];
        let m = hour_weekday_matrix(&queried(&txs, &["deleted"]));
        assert_eq!(m[0][9], 1);
        assert_eq!(m.iter().flatten().sum::<usize>(), 1);
    }
    // TS: "returns zeros for empty transactions"
    #[test]
    fn cancel_empty() {
        assert_eq!(
            cancel_stats(&[]),
            CancelStats {
                total: 0,
                cancelled: 0,
                rate: 0.
            }
        );
    }
    // TS: "computes total, cancelled, and rate while ignoring soft-deleted rows"
    #[test]
    fn cancel_ignores_deleted() {
        let ts = "2026-12-01T00:00:00.000Z";
        let txs = [
            tx("1", ts, "selesai"),
            tx("2", ts, "selesai"),
            tx("3", ts, "selesai"),
            tx("4", ts, "batal"),
            tx("5", ts, "batal"),
        ];
        assert_eq!(
            cancel_stats(&queried(&txs, &["5"])),
            CancelStats {
                total: 4,
                cancelled: 1,
                rate: 0.25
            }
        );
    }
    // TS: "computes division and returns 0 when count <= 0 or inputs are invalid"
    #[test]
    fn basket_division_invalid() {
        for (a, b, v) in [
            (150000., 3., 50000.),
            (10., 4., 2.5),
            (0., 5., 0.),
            (100000., 0., 0.),
            (100000., -2., 0.),
            (f64::NAN, 2., 0.),
            (100., f64::INFINITY, 0.),
        ] {
            assert_eq!(average_basket(a, b), v);
        }
    }
    // TS: "handles empty values and invalid windows"
    #[test]
    fn moving_empty_invalid() {
        assert!(moving_average(&[], 3.).is_empty());
        for w in [0., -2., f64::NAN] {
            assert_eq!(moving_average(&[10., 20., 30.], w), vec![None, None, None]);
        }
    }
    // TS: "computes trailing averages with leading nulls when window > 1"
    #[test]
    fn moving_trailing_windows() {
        let v = [10., 20., 30., 40., 50.];
        assert_eq!(
            moving_average(&v, 1.),
            vec![Some(10.), Some(20.), Some(30.), Some(40.), Some(50.)]
        );
        assert_eq!(
            moving_average(&v, 3.),
            vec![None, None, Some(20.), Some(30.), Some(40.)]
        );
        assert_eq!(moving_average(&[10., 20.], 5.), vec![None, None]);
    }
    // TS: "yields null only for windows containing non-finite numbers and recovers after"
    #[test]
    fn moving_non_finite_recovers() {
        assert_eq!(
            moving_average(&[10., 20., f64::NAN, 40., 50., 60.], 2.),
            vec![None, Some(15.), None, None, Some(45.), Some(55.)]
        );
    }
    // TS: "returns empty array for empty input"
    #[test]
    fn top_empty() {
        assert!(top_n_with_others(&[], 5.).is_empty());
    }
    // TS: "returns all rows sorted when n is greater than or equal to row count"
    #[test]
    fn top_all_sorted() {
        let rows = [
            label("Print", 30000.),
            label("Fotocopy", 50000.),
            label("Scan", 10000.),
        ];
        let expected = vec![rows[1].clone(), rows[0].clone(), rows[2].clone()];
        assert_eq!(top_n_with_others(&rows, 5.), expected);
        assert_eq!(top_n_with_others(&rows, 3.), expected);
    }
    // TS: "keeps top n and folds remaining rows into 'Lainnya'"
    #[test]
    fn top_folds_remainder() {
        let rows = [
            label("ATK", 5000.),
            label("Fotocopy", 50000.),
            label("Jilid", 15000.),
            label("Print", 30000.),
            label("Laminating", 10000.),
        ];
        assert_eq!(
            top_n_with_others(&rows, 2.),
            vec![
                label("Fotocopy", 50000.),
                label("Print", 30000.),
                label("Lainnya", 30000.)
            ]
        );
    }
    // TS: "merges folded remainder into existing 'Lainnya' row in top n instead of duplicating"
    #[test]
    fn top_merges_existing_lainnya() {
        let rows = [
            label("Fotocopy", 50000.),
            label("Lainnya", 25000.),
            label("Jilid", 15000.),
            label("Scan", 5000.),
        ];
        assert_eq!(
            top_n_with_others(&rows, 2.),
            vec![label("Fotocopy", 50000.), label("Lainnya", 45000.)]
        );
    }
    // TS: "handles n <= 0 by folding all rows into 'Lainnya'"
    #[test]
    fn top_zero_n() {
        assert_eq!(
            top_n_with_others(&[label("Fotocopy", 20000.), label("Print", 10000.)], 0.),
            vec![label("Lainnya", 30000.)]
        );
    }
    // TS: "returns empty array for empty/reversed or invalid range"
    #[test]
    fn fill_empty_reversed_invalid() {
        for (a, b) in [
            ("2026-03-10", "2026-03-05"),
            ("", ""),
            ("2026-02-30", "2026-03-02"),
        ] {
            assert!(fill_days(&[], a, b).is_empty());
        }
    }
    // TS: "fills days with no data as zero count and total across month and year boundaries"
    #[test]
    fn fill_across_year() {
        assert_eq!(
            days_vec(fill_days(&[], "2025-12-30", "2026-01-02")),
            expected_days(&[
                ("2025-12-30", 0, 0),
                ("2025-12-31", 0, 0),
                ("2026-01-01", 0, 0),
                ("2026-01-02", 0, 0)
            ])
        );
    }
    // TS: "preserves existing day totals, includes leap Feb 29, and drops out-of-range days"
    #[test]
    fn fill_leap_merge_excludes_outside() {
        let sparse = [
            day("2024-02-27", 1, 5000),
            day("2024-02-28", 3, 45000),
            day("2024-03-01", 2, 20000),
            day("2024-03-01", 1, 10000),
        ];
        assert_eq!(
            days_vec(fill_days(&sparse, "2024-02-28", "2024-03-01")),
            expected_days(&[
                ("2024-02-28", 3, 45000),
                ("2024-02-29", 0, 0),
                ("2024-03-01", 3, 30000)
            ])
        );
    }
    #[test]
    fn lainnya_always_last() {
        let categories = by_category(&[item("s4", 1, 999), item("s3", 1, 1)], &services());
        assert_eq!(categories.last().unwrap().category, "lainnya");
        let rows = [
            label("Lainnya", 100.),
            label("Print", 20.),
            label("Scan", 10.),
        ];
        assert_eq!(
            top_n_with_others(&rows, 3.).last().unwrap().label,
            "Lainnya"
        );
        assert_eq!(
            top_n_with_others(&rows, 2.),
            vec![label("Print", 20.), label("Lainnya", 110.)]
        );
    }

    #[test]
    fn transaction_revenue_dan_completed_revenue_kecualikan_pass_through_dan_batal() {
        let mut t_srv = tx("srv", "2026-12-17T03:00:00Z", "selesai");
        t_srv.total = 15_000;

        let mut t_mix = tx("mix", "2026-12-17T04:00:00Z", "selesai");
        t_mix.total = 215_000;
        t_mix.pass_through = 200_000;

        let mut t_trf = tx("trf", "2026-12-17T05:00:00Z", "selesai");
        t_trf.total = 105_000;
        t_trf.pass_through = 100_000;

        let mut t_void = tx("void", "2026-12-17T06:00:00Z", "batal");
        t_void.total = 505_000;
        t_void.pass_through = 500_000;

        assert_eq!(transaction_revenue(&t_srv), 15_000);
        assert_eq!(transaction_revenue(&t_mix), 15_000);
        assert_eq!(transaction_revenue(&t_trf), 5_000);
        assert_eq!(
            completed_revenue(&[t_srv, t_mix, t_trf, t_void]),
            35_000
        );
    }

    #[test]
    fn fill_days_membawa_modal_barang_terjual() {
        let hari = |cost| DayTotal {
            date: "2026-12-02".into(),
            count: 1,
            total: 10_000,
            cost,
        };
        let isi = fill_days(&[hari(6_000), hari(1_500)], "2026-12-01", "2026-12-02");
        assert_eq!((isi[0].cost, isi[1].cost), (0, 7_500));
    }

    #[test]
    fn by_category_mengelompokkan_baris_admin_transfer_ke_transfer() {
        let rows = by_category(
            &[
                item("s1", 10, 5_000),
                ServiceTotal {
                    service_id: "transfer:transfer_bank".into(),
                    name: "Admin Transfer Bank".into(),
                    qty: 2,
                    total: 10_000,
                },
                ServiceTotal {
                    service_id: "transfer:tarik_tunai".into(),
                    name: "Admin Tarik Tunai".into(),
                    qty: 1,
                    total: 5_000,
                },
            ],
            &services(),
        );
        assert_eq!(
            rows,
            vec![
                CategoryTotal {
                    category: "transfer".into(),
                    qty: 3,
                    total: 15_000,
                },
                CategoryTotal {
                    category: "fotocopy".into(),
                    qty: 10,
                    total: 5_000,
                },
            ]
        );
    }
}
