//! Two weeks of believable shop history: sales, restocks, expenses and one open udhaar.

use super::customers::SEED_CUSTOMERS;
use super::items::{SeedItem, SEED_ITEMS};
use crate::domain::{CreditStatus, Entry, EntryItem, EntryType, PaymentMethod, Source, Unit};
use crate::utils::ids::entry_id;
use crate::utils::random::SeededRng;
use crate::utils::time::{ist_day, ist_timestamp, weekday_of};

const HISTORY_DAYS: i64 = 14;
/// Tel appears in ~20% of sales, so it runs low.
const TEL_SHARE: f64 = 0.2;
/// Weighted towards the morning and evening rush.
const BUSY_HOURS: &[u32] = &[8, 9, 9, 10, 10, 11, 12, 13, 16, 17, 18, 18, 19, 19, 19, 20, 20, 21];

fn stamp(days_ago: i64, hour: u32, minute: u32) -> String {
    format!("{} {hour:02}:{minute:02}:00", ist_day(-days_ago))
}

fn entry(created_at: String, f: impl FnOnce(&mut Entry)) -> Entry {
    let mut e = Entry::blank(entry_id(&created_at), created_at);
    f(&mut e);
    e
}

fn quantity_for(rng: &mut SeededRng, it: &SeedItem) -> f64 {
    let (lo, hi) = it.sale_range;
    let q = lo + rng.next_f64() * (hi - lo);
    match it.unit {
        Unit::Pcs | Unit::Pack | Unit::Dozen => q.round().max(1.0),
        _ => ((q * 2.0).round() / 2.0).max(0.5),
    }
}

fn random_sale(rng: &mut SeededRng, created_at: String, key: String) -> Entry {
    let mut chosen: Vec<&SeedItem> = Vec::new();
    if rng.next_f64() < TEL_SHARE {
        chosen.push(SEED_ITEMS.iter().find(|i| i.item == "tel").expect("tel in seed"));
    }
    let lines = 1 + (rng.next_f64() * 3.0) as usize;
    while chosen.len() < lines {
        let it = rng.pick(SEED_ITEMS);
        if !chosen.iter().any(|c| c.item == it.item) {
            chosen.push(it);
        }
    }
    let mut amount = 0.0;
    let items: Vec<EntryItem> = chosen
        .iter()
        .map(|it| {
            let q = quantity_for(rng, it);
            amount += q * it.price;
            let mut line = EntryItem::new(it.item, Some(q), Some(it.unit));
            line.rate = Some(it.price);
            line.line_total = Some(q * it.price);
            line
        })
        .collect();

    let r = rng.next_f64();
    let method = if r < 0.6 { Some(PaymentMethod::Upi) } else if r < 0.9 { Some(PaymentMethod::Cash) } else { None };
    let customer = match method {
        Some(_) if rng.next_f64() < 0.3 => Some(rng.pick(SEED_CUSTOMERS).0),
        Some(_) => None,
        None => Some(rng.pick(&SEED_CUSTOMERS[1..]).0), // udhaar always has a customer
    };

    entry(created_at, |e| {
        e.payment_method = method;
        e.amount = Some((amount / 10.0).round() * 10.0);
        e.credit_status = Some(if method.is_some() { CreditStatus::Paid } else { CreditStatus::Credit });
        e.customer_id = customer.map(Into::into);
        e.source = if method == Some(PaymentMethod::Upi) { Source::UpiVerified } else { Source::OwnerEntered };
        e.idempotency_key = Some(key);
        e.items = items;
    })
}

pub fn generate_history(seed: u32) -> Vec<Entry> {
    let mut rng = SeededRng::new(seed);
    let now = ist_timestamp();
    let mut out = Vec::new();

    for days_ago in (0..=HISTORY_DAYS).rev() {
        let weekday = weekday_of(&ist_day(-days_ago));
        let base = if weekday == 0 || weekday == 6 { 14.0 } else { 9.0 };
        let count = (base + rng.next_f64() * 6.0) as usize;
        for s in 0..count {
            let hour = *rng.pick(BUSY_HOURS);
            let created_at = stamp(days_ago, hour, (rng.next_f64() * 60.0) as u32);
            let sale = random_sale(&mut rng, created_at.clone(), format!("seed-{days_ago}-{s}"));
            if created_at <= now {
                out.push(sale); // nothing in the future
            }
        }
        if days_ago % 5 == 0 && days_ago > 0 {
            out.push(entry(stamp(days_ago, 7, 30), |e| {
                e.kind = EntryType::Restock;
                e.payment_method = Some(PaymentMethod::Cash);
                e.amount = Some(2400.0);
                e.supplier = Some("Agarwal Traders".into());
                e.idempotency_key = Some(format!("seed-restock-{days_ago}"));
                e.items = vec![EntryItem::new("basmati chawal", Some(20.0), Some(Unit::Kg)), EntryItem::new("tukda chawal", Some(20.0), Some(Unit::Kg))];
            }));
        }
    }
    out.push(entry(stamp(10, 12, 0), |e| {
        e.kind = EntryType::Expense;
        e.payment_method = Some(PaymentMethod::Cash);
        e.amount = Some(1200.0);
        e.note = Some("bijli bill".into());
        e.idempotency_key = Some("seed-bijli".into());
    }));
    out.push(entry(stamp(3, 11, 0), |e| {
        e.kind = EntryType::Expense;
        e.payment_method = Some(PaymentMethod::Upi);
        e.amount = Some(5000.0);
        e.note = Some("dukaan kiraya".into());
        e.idempotency_key = Some("seed-kiraya".into());
    }));
    // Sharma ji owes Rs 500 (used by the reminder demo).
    out.push(entry(stamp(4, 18, 15), |e| {
        e.amount = Some(500.0);
        e.credit_status = Some(CreditStatus::Credit);
        e.customer_id = Some("c_sharma".into());
        e.note = Some("mahine ka saaman".into());
        e.idempotency_key = Some("seed-sharma-udhaar".into());
    }));
    out
}
