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
        let e = groups
            .entry(
                lookup
                    .get(i.service_id.as_str())
                    .copied()
                    .unwrap_or("lainnya"),
            )
            .or_default();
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
        b.total
            .cmp(&a.total)
            .then(b.qty.cmp(&a.qty))
            .then(a.category.cmp(&b.category))
    });
    rows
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
    sorted
}
pub fn fill_days(days: &[DayTotal], from: &str, to: &str) -> Vec<DayTotal> {
    let mut map: HashMap<&str, (i64, i64)> = HashMap::new();
    for d in days {
        let e = map.entry(&d.date).or_default();
        e.0 += d.count;
        e.1 += d.total;
    }
    each_date_in_range(from, to)
        .into_iter()
        .map(|date| {
            let (count, total) = map.get(date.as_str()).copied().unwrap_or_default();
            DayTotal { date, count, total }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rentang_sebelumnya_melintasi_tahun_dan_kabisat() {
        assert_eq!(
            previous_range("2024-03-01", "2024-03-01"),
            ("2024-02-29".into(), "2024-02-29".into())
        );
        assert_eq!(
            previous_range("2026-01-01", "2026-01-07"),
            ("2025-12-25".into(), "2025-12-31".into())
        );
        assert_eq!(
            previous_range("2026-02-30", "2026-03-01"),
            ("".into(), "".into())
        );
    }
    #[test]
    fn perubahan_dan_rata_rata() {
        assert_eq!(
            delta(150.0, 100.0),
            Delta {
                abs: 50.0,
                pct: Some(50.0)
            }
        );
        assert_eq!(delta(5.0, 0.0).pct, None);
        assert_eq!(average_basket(10.0, 4.0), 2.5);
        assert_eq!(
            moving_average(&[10.0, 20.0, f64::NAN, 40.0, 50.0], 2.0),
            vec![None, Some(15.0), None, None, Some(45.0)]
        );
    }
    #[test]
    fn isi_tanggal_dan_kelompok_lainnya() {
        let days = fill_days(&[], "2024-02-28", "2024-03-01");
        assert_eq!(
            days.iter().map(|d| d.date.as_str()).collect::<Vec<_>>(),
            vec!["2024-02-28", "2024-02-29", "2024-03-01"]
        );
        let rows = vec![
            LabelValue {
                label: "A".into(),
                value: 5.0,
            },
            LabelValue {
                label: "B".into(),
                value: 2.0,
            },
        ];
        assert_eq!(
            top_n_with_others(&rows, 1.0),
            vec![
                rows[0].clone(),
                LabelValue {
                    label: "Lainnya".into(),
                    value: 2.0
                }
            ]
        );
    }
}
