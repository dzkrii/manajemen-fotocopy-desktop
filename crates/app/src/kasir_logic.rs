//! Logika keranjang kasir tanpa dependensi UI atau backend.
use crate::format::{PriceTier, format_rupiah, resolve_effective_unit_price};
use fotocopy_core::{
    services::Service,
    transactions::{CreateInput, InputItem},
};

#[derive(Clone)]
pub struct CartEntry {
    pub service: Service,
    pub qty: i64,
}
#[derive(Default)]
pub struct KasirCart {
    pub cart: Vec<CartEntry>,
    pub customer_name: String,
    pub note: String,
    pub paid_input: String,
    pub submit_error: Option<String>,
    pub submitting: bool,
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
        self.paid() - self.total()
    }
    pub fn can_submit(&self) -> bool {
        !self.cart.is_empty() && self.paid() >= self.total() && !self.submitting
    }
    fn sync_paid(&mut self) {
        if self.payment_method() != "tunai" {
            let total = self.total();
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
    pub fn clear(&mut self) {
        self.cart.clear();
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
        if self.cart.is_empty() {
            self.submit_error =
                Some("Keranjang masih kosong. Pilih layanan terlebih dahulu.".into());
            return None;
        }
        if self.paid() < self.total() {
            self.submit_error = Some(format!(
                "Nominal bayar kurang {}.",
                format_rupiah(Some((self.total() - self.paid()) as f64))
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
    pub fn checkout_succeeded(&mut self) {
        self.clear();
        self.payment_method = "tunai".into();
        self.submitting = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn service() -> Service {
        Service {
            id: "s".into(),
            name: "Fotocopy".into(),
            category: "fotocopy".into(),
            unit: "lembar".into(),
            price: 300,
            active: true,
            created_at: String::new(),
            updated_at: String::new(),
            tiers: vec![fotocopy_core::services::PriceTier {
                id: "t".into(),
                min_qty: 50,
                price: 250,
            }],
            stock_usage: vec![],
        }
    }
    #[test]
    fn harga_bertingkat_pembulatan_dan_pembayaran_non_tunai() {
        let mut cart = KasirCart::new();
        cart.add(service(), 50.0);
        assert_eq!(cart.total(), 12500);
        assert_eq!(cart.total_items(), 50);
        cart.update_qty("s", 1_500_000.4);
        assert_eq!(cart.cart[0].qty, 1_000_000);
        cart.update_qty("s", 49.6);
        assert_eq!(cart.cart[0].qty, 50);
        cart.set_payment_method("qris");
        assert_eq!(cart.paid(), 12500);
        assert_eq!(cart.change(), 0);
        assert!(cart.can_submit());
    }
    #[test]
    fn validasi_pembayaran_dan_pembersihan() {
        let mut cart = KasirCart::new();
        assert!(cart.create_input().is_none());
        assert_eq!(
            cart.submit_error.as_deref(),
            Some("Keranjang masih kosong. Pilih layanan terlebih dahulu.")
        );
        cart.add(service(), 10.0);
        cart.set_quick_cash(2000);
        assert!(cart.create_input().is_none());
        assert_eq!(
            cart.submit_error.as_deref(),
            Some("Nominal bayar kurang Rp 1.000.")
        );
        cart.set_quick_cash(5000);
        cart.customer_name = " Dina ".into();
        let input = cart.create_input().unwrap();
        assert_eq!(input.customer_name.as_deref(), Some("Dina"));
        assert_eq!(input.items[0].qty, 10);
        assert_eq!(cart.change(), 2000);
        cart.checkout_succeeded();
        assert!(cart.cart.is_empty());
        assert_eq!(cart.payment_method(), "tunai");
        assert!(cart.paid_input.is_empty());
    }
}
