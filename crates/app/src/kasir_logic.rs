//! Logika keranjang kasir tanpa dependensi UI atau backend.
use crate::format::{PriceTier, format_rupiah, resolve_effective_unit_price};
use fotocopy_core::{
    services::Service,
    transactions::{CreateInput, InputItem, Transaction, TransferInput},
};

/// Pencarian katalog seperti controller: alias diperluas per kata sebelum pencocokan.
pub fn filter_services<'a>(
    services: &'a [Service],
    query: &str,
    category: &str,
) -> Vec<&'a Service> {
    let q = query
        .split_whitespace()
        .map(|word| match word.to_lowercase().as_str() {
            "fc" | "fotokopi" => "fotocopy".to_owned(),
            "bw" => "hitam putih".to_owned(),
            other => other.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(" ");
    services
        .iter()
        .filter(|s| {
            if category != "semua" && category != s.category {
                return false;
            }
            let label = match s.category.as_str() {
                "fotocopy" => "Fotocopy",
                "print" => "Print",
                "scan" => "Scan",
                "jilid" => "Jilid",
                "laminating" => "Laminating",
                "atk" => "ATK",
                "lainnya" => "Lainnya",
                other => other,
            };
            q.is_empty()
                || s.name.to_lowercase().contains(&q)
                || label.to_lowercase().contains(&q)
                || s.unit.to_lowercase().contains(&q)
        })
        .collect()
}

/// Daftar jenis layanan transfer yang didukung backend `fotocopy-core`.
pub const TRANSFER_KINDS: [(&str, &str); 5] = [
    ("transfer_bank", "Transfer Bank"),
    ("tarik_tunai", "Tarik Tunai"),
    ("topup_ewallet", "Top Up E-Wallet"),
    ("bayar_tagihan", "Bayar Tagihan"),
    ("lainnya", "Lainnya"),
];

/// Label Bahasa Indonesia untuk kode jenis transfer.
pub fn transfer_kind_label(kind: &str) -> &'static str {
    TRANSFER_KINDS
        .iter()
        .find(|(code, _)| *code == kind)
        .map(|(_, label)| *label)
        .unwrap_or("Lainnya")
}

/// Memvalidasi dan membentuk `TransferLine` sesuai aturan core.
pub fn validate_transfer_line(
    kind: &str,
    amount: i64,
    fee: i64,
    note: &str,
) -> Result<TransferLine, String> {
    if !TRANSFER_KINDS.iter().any(|(code, _)| *code == kind) {
        return Err("Jenis transfer tidak valid.".into());
    }
    if amount <= 0 {
        return Err("Nominal transfer harus lebih dari 0.".into());
    }
    if fee < 0 {
        return Err("Biaya admin tidak boleh negatif.".into());
    }
    let trimmed = note.trim();
    if trimmed.chars().count() > 200 {
        return Err("Catatan transfer maksimal 200 karakter.".into());
    }
    if amount.checked_add(fee).is_none() {
        return Err("Nominal dan biaya admin terlalu besar.".into());
    }
    Ok(TransferLine {
        kind: kind.to_string(),
        amount,
        fee,
        note: (!trimmed.is_empty()).then(|| trimmed.to_string()),
    })
}

/// Menentukan apakah ubin khusus "Transfer / BRILink" tampil untuk kata kunci pencarian.
pub fn transfer_tile_matches_query(query: &str) -> bool {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|word| word.to_lowercase())
        .collect();
    if tokens.is_empty() {
        return true;
    }
    const KEYWORDS: &str =
        "transfer brilink tarik tunai topup e-wallet ewallet bayar tagihan admin";
    tokens.iter().all(|tok| KEYWORDS.contains(tok.as_str()))
}

#[derive(Clone)]
pub struct CartEntry {
    pub service: Service,
    pub qty: i64,
}
#[derive(Clone, Debug)]
pub struct TransferLine { pub kind: String, pub amount: i64, pub fee: i64, pub note: Option<String> }
#[derive(Default)]
pub struct KasirCart {
    pub cart: Vec<CartEntry>,
    pub transfers: Vec<TransferLine>,
    pub customer_name: String,
    pub note: String,
    pub paid_input: String,
    pub submit_error: Option<String>,
    pub submitting: bool,
    pub last_success: Option<Transaction>,
    payment_method: String,
}
impl KasirCart {
    pub fn new() -> Self {
        Self {
            payment_method: "tunai".into(),
            ..Self::default()
        }
    }
    pub fn payment_method(&self) -> &str {
        if self.payment_method.is_empty() {
            "tunai"
        } else {
            &self.payment_method
        }
    }
    pub fn set_payment_method(&mut self, method: &str) {
        self.payment_method = method.into();
        self.sync_paid();
    }
    pub fn unit_price(entry: &CartEntry) -> i64 {
        let tiers: Vec<_> = entry
            .service
            .tiers
            .iter()
            .map(|t| PriceTier {
                id: t.id.clone(),
                service_id: entry.service.id.clone(),
                min_qty: t.min_qty as f64,
                price: t.price as f64,
            })
            .collect();
        resolve_effective_unit_price(entry.service.price as f64, &tiers, entry.qty as f64).0 as i64
    }
    pub fn total(&self) -> i64 {
        self.cart.iter().map(|e| Self::unit_price(e) * e.qty).sum()
    }
    pub fn transfers_total(&self) -> i64 { self.transfers.iter().fold(0_i64, |a, t| a.saturating_add(t.amount).saturating_add(t.fee)) }
    pub fn pass_through(&self) -> i64 { self.transfers.iter().fold(0_i64, |a, t| a.saturating_add(t.amount)) }
    pub fn grand_total(&self) -> i64 { self.total().saturating_add(self.transfers_total()) }
    pub fn total_items(&self) -> i64 {
        self.cart.iter().map(|e| e.qty).sum()
    }
    pub fn paid(&self) -> i64 {
        self.paid_input
            .chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap_or(0)
    }
    pub fn change(&self) -> i64 {
        self.paid() - self.grand_total()
    }
    pub fn can_submit(&self) -> bool {
        (!self.cart.is_empty() || !self.transfers.is_empty()) && self.paid() >= self.grand_total() && !self.submitting
    }
    fn sync_paid(&mut self) {
        if self.payment_method() != "tunai" {
            let total = self.grand_total();
            self.paid_input = if total > 0 {
                total.to_string()
            } else {
                String::new()
            };
        }
    }
    pub fn add(&mut self, service: Service, qty: f64) {
        self.submit_error = None;
        if !qty.is_finite() || qty <= 0.0 {
            return;
        }
        let qty = (qty + 0.5).floor().min(1_000_000.0) as i64;
        if qty <= 0 {
            return;
        }
        if let Some(e) = self.cart.iter_mut().find(|e| e.service.id == service.id) {
            e.qty = (e.qty + qty).min(1_000_000)
        } else {
            self.cart.push(CartEntry { service, qty })
        }
        self.sync_paid();
    }
    pub fn update_qty(&mut self, id: &str, qty: f64) {
        self.submit_error = None;
        let qty = if qty.is_finite() && qty > 0.0 {
            (qty + 0.5).floor().min(1_000_000.0) as i64
        } else {
            0
        };
        if qty <= 0 {
            self.cart.retain(|e| e.service.id != id)
        } else if let Some(e) = self.cart.iter_mut().find(|e| e.service.id == id) {
            e.qty = qty
        }
        self.sync_paid();
    }
    pub fn remove(&mut self, id: &str) {
        self.submit_error = None;
        self.cart.retain(|e| e.service.id != id);
        self.sync_paid();
    }
    pub fn add_transfer(&mut self, line: TransferLine) {
        self.submit_error = None;
        self.transfers.push(line);
        self.sync_paid();
    }
    pub fn update_transfer(&mut self, index: usize, line: TransferLine) {
        self.submit_error = None;
        if let Some(slot) = self.transfers.get_mut(index) {
            *slot = line;
        }
        self.sync_paid();
    }
    pub fn remove_transfer(&mut self, index: usize) {
        self.submit_error = None;
        if index < self.transfers.len() {
            self.transfers.remove(index);
        }
        self.sync_paid();
    }
    pub fn clear(&mut self) {
        self.cart.clear();
        self.transfers.clear();
        self.customer_name.clear();
        self.note.clear();
        self.paid_input.clear();
        self.submit_error = None;
    }
    pub fn set_quick_cash(&mut self, amount: i64) {
        self.submit_error = None;
        self.paid_input = amount.to_string();
    }
    pub fn create_input(&mut self) -> Option<CreateInput> {
        if self.submitting {
            return None;
        }
        if self.cart.is_empty() && self.transfers.is_empty() {
            self.submit_error =
                Some("Keranjang masih kosong. Pilih layanan terlebih dahulu.".into());
            return None;
        }
        if self.paid() < self.grand_total() {
            self.submit_error = Some(format!(
                "Nominal bayar kurang {}.",
                format_rupiah(Some((self.grand_total() - self.paid()) as f64))
            ));
            return None;
        }
        self.submit_error = None;
        let optional = |s: &str| {
            let s = s.trim();
            if s.is_empty() {
                None
            } else {
                Some(s.to_string())
            }
        };
        Some(CreateInput {
            transfers: self.transfers.iter().map(|t| TransferInput { kind: t.kind.clone(), amount: t.amount, fee: t.fee, note: t.note.clone() }).collect(),
            customer_name: optional(&self.customer_name),
            note: optional(&self.note),
            payment_method: self.payment_method().into(),
            paid: self.paid(),
            items: self
                .cart
                .iter()
                .map(|e| InputItem {
                    service_id: e.service.id.clone(),
                    qty: e.qty,
                })
                .collect(),
        })
    }
    pub fn record_success(&mut self, transaction: Transaction) {
        self.last_success = Some(transaction);
        self.checkout_succeeded();
    }
    pub fn dismiss_success(&mut self) {
        self.last_success = None;
    }
    pub fn checkout_succeeded(&mut self) {
        self.clear();
        self.payment_method = "tunai".into();
        self.submitting = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fotocopy_core::services::PriceTier as CoreTier;
    fn service(
        id: &str,
        name: &str,
        category: &str,
        unit: &str,
        price: i64,
        active: bool,
    ) -> Service {
        Service {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            unit: unit.into(),
            price,
            active,
            created_at: "2026-12-06T00:00:00.000Z".into(),
            updated_at: "2026-12-06T00:00:00.000Z".into(),
            tiers: vec![],
            stock_usage: vec![],
        }
    }
    fn services() -> Vec<Service> {
        let mut fc = service(
            "srv-fc-a4-bw",
            "Fotocopy A4 Hitam Putih",
            "fotocopy",
            "lembar",
            300,
            true,
        );
        fc.tiers.push(CoreTier {
            id: "t1".into(),
            min_qty: 50,
            price: 250,
        });
        vec![
            fc,
            service(
                "srv-fc-f4-bw",
                "Fotocopy F4 Hitam Putih",
                "fotocopy",
                "lembar",
                350,
                true,
            ),
            service("srv-pr-a4", "Print A4", "print", "lembar", 500, true),
            service(
                "srv-pr-a4-clr",
                "Print A4 Warna Full",
                "print",
                "lembar",
                2000,
                true,
            ),
            service(
                "srv-jilid-lakban",
                "Jilid Lakban Biasa",
                "jilid",
                "jilid",
                4000,
                true,
            ),
            service(
                "srv-jilid-spiral",
                "Jilid Spiral Kawat",
                "jilid",
                "jilid",
                12000,
                true,
            ),
            service(
                "srv-laminating",
                "Laminating A4 / KTP",
                "laminating",
                "lembar",
                4000,
                true,
            ),
            service(
                "srv-nonaktif",
                "Print Kalkir A3 Arsip",
                "print",
                "lembar",
                6000,
                false,
            ),
        ]
    }
    fn transaction() -> Transaction {
        Transaction {
            pass_through: 0,
            transfers: None,
            id: "tx-1".into(),
            number: "TRX-20261206-0001".into(),
            total: 3000,
            paid: 5000,
            change: 2000,
            payment_method: "tunai".into(),
            customer_name: None,
            note: None,
            status: "selesai".into(),
            created_at: "2026-12-06T00:00:00.000Z".into(),
            updated_at: "2026-12-06T00:00:00.000Z".into(),
            items: None,
        }
    }
    // TS: "filters the catalog with fc and bw aliases"
    #[test]
    fn filters_catalog_fc_bw_aliases() {
        let services = services();
        let ids = |q| {
            filter_services(&services, q, "semua")
                .into_iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("fc a4 bw"), vec!["srv-fc-a4-bw"]);
        assert_eq!(ids("bw"), vec!["srv-fc-a4-bw", "srv-fc-f4-bw"]);
    }
    // TS: "clears customer name and note when clearing the cart"
    #[test]
    fn clears_customer_name_note_and_cart() {
        let mut cart = KasirCart::new();
        cart.cart = vec![CartEntry {
            service: services()[0].clone(),
            qty: 2,
        }];
        cart.customer_name = "Dina".into();
        cart.note = "Ambil sore".into();
        cart.paid_input = "5000".into();
        cart.clear();
        assert!(cart.cart.is_empty());
        assert_eq!(cart.customer_name, "");
        assert_eq!(cart.note, "");
        assert_eq!(cart.paid_input, "");
    }
    // TS: "loads services, computes tier pricing, clamps qty, and syncs non-cash paid"
    #[test]
    fn tier_price_clamps_qty_syncs_non_cash() {
        // Backend loading is external to the pure cart; inject the matching catalog.
        let services = services();
        let fc = services
            .iter()
            .find(|s| s.id == "srv-fc-a4-bw")
            .unwrap()
            .clone();
        let mut cart = KasirCart::new();
        cart.add(fc, 50.);
        assert_eq!(KasirCart::unit_price(&cart.cart[0]), 250);
        assert_eq!(cart.total(), 12500);
        assert_eq!(cart.total_items(), 50);
        cart.update_qty("srv-fc-a4-bw", 1_500_000.4);
        assert_eq!(cart.cart[0].qty, 1_000_000);
        cart.update_qty("srv-fc-a4-bw", 49.6);
        assert_eq!(cart.cart[0].qty, 50);
        cart.set_payment_method("qris");
        assert_eq!(cart.paid_input, "12500");
        assert_eq!(cart.paid(), 12500);
        assert_eq!(cart.change(), 0);
        assert!(cart.can_submit());
    }
    // TS: "validates empty cart and insufficient payment in Indonesian, and completes checkout"
    #[test]
    fn validates_payment_completes_checkout() {
        let mut cart = KasirCart::new();
        assert!(cart.create_input().is_none());
        assert_eq!(
            cart.submit_error.as_deref(),
            Some("Keranjang masih kosong. Pilih layanan terlebih dahulu.")
        );
        cart.add(services()[0].clone(), 10.);
        cart.set_quick_cash(2000);
        assert!(!cart.can_submit());
        assert!(cart.create_input().is_none());
        assert!(
            cart.submit_error
                .as_deref()
                .unwrap()
                .contains("Nominal bayar kurang")
        );
        cart.set_quick_cash(5000);
        assert!(cart.can_submit());
        let input = cart.create_input().unwrap();
        assert_eq!(input.paid, 5000);
        assert_eq!(input.items[0].qty, 10);
        assert_eq!(input.items[0].service_id, "srv-fc-a4-bw");
        let tx = transaction();
        cart.record_success(tx.clone());
        assert_eq!(cart.last_success.as_ref().unwrap().id, tx.id);
        assert!(cart.cart.is_empty());
        assert_eq!(cart.paid_input, "");
        assert_eq!(cart.payment_method(), "tunai");
        cart.dismiss_success();
        assert!(cart.last_success.is_none());
    }
    #[test]
    fn filter_category_alias_unit_and_empty() {
        let services = services();
        assert_eq!(filter_services(&services, " FOTOKOPI ", "print").len(), 0);
        assert_eq!(
            filter_services(&services, "  fc   a4 bw  ", "fotocopy").len(),
            1
        );
        assert_eq!(filter_services(&services, "jilid", "jilid").len(), 2);
        assert_eq!(filter_services(&services, "", "print").len(), 3);
        assert_eq!(filter_services(&services, "lembar", "semua").len(), 6);
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;
    #[test]
    fn transfer_keranjang_mencakup_nominal_dan_admin() {
        let mut cart = KasirCart::new();
        cart.transfers.push(TransferLine { kind: "transfer_bank".into(), amount: 100_000, fee: 5_000, note: None });
        cart.paid_input = "110000".into();
        assert_eq!((cart.transfers_total(), cart.pass_through(), cart.grand_total(), cart.change()), (105_000, 100_000, 105_000, 5_000));
        assert_eq!(cart.create_input().unwrap().transfers.len(), 1);
        cart.clear();
        assert!(cart.transfers.is_empty());
    }

    #[test]
    fn ubin_transfer_cocok_dengan_kata_kunci_relevan() {
        assert!(transfer_tile_matches_query(""));
        assert!(transfer_tile_matches_query("   "));
        assert!(transfer_tile_matches_query("transfer"));
        assert!(transfer_tile_matches_query("BRILink"));
        assert!(transfer_tile_matches_query("tarik tunai"));
        assert!(transfer_tile_matches_query("admin"));
        assert!(!transfer_tile_matches_query("fotocopy"));
        assert!(!transfer_tile_matches_query("jilid"));
        assert!(!transfer_tile_matches_query("transfer xyz"));
    }

    #[test]
    fn validasi_dan_mutasi_transfer_keranjang() {
        assert_eq!(transfer_kind_label("transfer_bank"), "Transfer Bank");
        assert_eq!(transfer_kind_label("tarik_tunai"), "Tarik Tunai");
        assert_eq!(transfer_kind_label("topup_ewallet"), "Top Up E-Wallet");
        assert_eq!(transfer_kind_label("bayar_tagihan"), "Bayar Tagihan");
        assert_eq!(transfer_kind_label("lainnya"), "Lainnya");

        assert!(validate_transfer_line("transfer_bank", 0, 5000, "").is_err());
        assert!(validate_transfer_line("transfer_bank", 50_000, -1, "").is_err());
        let too_long = "a".repeat(201);
        assert!(validate_transfer_line("transfer_bank", 50_000, 5000, &too_long).is_err());

        let exact_200 = "b".repeat(200);
        let ok = validate_transfer_line("topup_ewallet", 100_000, 0, &format!("  {exact_200}  ")).unwrap();
        assert_eq!(ok.note.as_deref(), Some(exact_200.as_str()));

        let mut cart = KasirCart::new();
        cart.set_payment_method("qris");
        cart.add_transfer(ok);
        assert_eq!(cart.paid(), 100_000);
        let updated = validate_transfer_line("tarik_tunai", 200_000, 5_000, "Budi").unwrap();
        cart.update_transfer(0, updated);
        assert_eq!(cart.paid(), 205_000);
        cart.remove_transfer(0);
        assert!(cart.transfers.is_empty());
        assert_eq!(cart.paid(), 0);
    }
}
