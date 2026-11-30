//! Pure arithmetic over entries: the single source of every total MunimJi shows or speaks.
use std::collections::HashMap;

use serde::Serialize;

use crate::domain::{CreditStatus, Entry, EntryType, PaymentMethod, Unit};
use crate::utils::format::round2;
use crate::utils::time::weekday_of;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SalesSummary {
    pub total: f64,
    pub upi: f64,
    pub cash: f64,
    pub udhaar: f64,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TopItem {
    pub item: String,
    pub times: usize,
    pub quantity: f64,
    pub unit: Option<Unit>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Bucket {
    pub key: u32,
    pub count: usize,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DaySummary {
    pub day: String,
    #[serde(flatten)]
    pub sales: SalesSummary,
}

fn active_sales(entries: &[Entry]) -> impl Iterator<Item = &Entry> {
    entries.iter().filter(|e| e.kind == EntryType::Sale && e.is_active())
}

fn sum<'a>(it: impl Iterator<Item = &'a Entry>) -> f64 {
    round2(it.filter_map(|e| e.amount).sum())
}

pub fn sales_summary(entries: &[Entry]) -> SalesSummary {
    let paid = |m: PaymentMethod| move |e: &&Entry| e.credit_status == Some(CreditStatus::Paid) && e.payment_method == Some(m);
    SalesSummary {
        total: sum(active_sales(entries)),
        upi: sum(active_sales(entries).filter(paid(PaymentMethod::Upi))),
        cash: sum(active_sales(entries).filter(paid(PaymentMethod::Cash))),
        udhaar: sum(active_sales(entries).filter(|e| e.credit_status == Some(CreditStatus::Credit))),
        count: active_sales(entries).count(),
    }
}

pub fn expenses(entries: &[Entry]) -> f64 {
    sum(entries.iter().filter(|e| matches!(e.kind, EntryType::Expense | EntryType::Restock) && e.is_active()))
}

pub fn settlements(entries: &[Entry]) -> f64 {
    sum(entries.iter().filter(|e| e.kind == EntryType::Settlement && e.is_active()))
}

pub fn top_items(entries: &[Entry], limit: usize) -> Vec<TopItem> {
    let mut map: HashMap<&str, TopItem> = HashMap::new();
    for e in active_sales(entries) {
        for it in &e.items {
            let row = map.entry(&it.name).or_insert_with(|| TopItem { item: it.name.clone(), times: 0, quantity: 0.0, unit: it.unit });
            row.times += 1;
            row.quantity = round2(row.quantity + it.quantity.unwrap_or(0.0));
        }
    }
    let mut rows: Vec<TopItem> = map.into_values().collect();
    rows.sort_by(|a, b| b.times.cmp(&a.times).then(b.quantity.total_cmp(&a.quantity)).then(a.item.cmp(&b.item)));
    rows.truncate(limit);
    rows
}

fn bucketed(entries: &[Entry], n: u32, key: impl Fn(&Entry) -> u32) -> Vec<Bucket> {
    let mut rows: Vec<Bucket> = (0..n).map(|k| Bucket { key: k, ..Default::default() }).collect();
    for e in active_sales(entries) {
        if let Some(row) = rows.get_mut(key(e) as usize) {
            row.count += 1;
            row.total = round2(row.total + e.amount.unwrap_or(0.0));
        }
    }
    rows
}

/// Sales per hour of day (0..23).
pub fn by_hour(entries: &[Entry]) -> Vec<Bucket> {
    bucketed(entries, 24, |e| e.created_at.get(11..13).and_then(|h| h.parse().ok()).unwrap_or(0))
}

/// Sales per weekday (0 = Sunday).
pub fn by_weekday(entries: &[Entry]) -> Vec<Bucket> {
    bucketed(entries, 7, |e| weekday_of(&e.created_at[..10]))
}

pub fn by_day(entries: &[Entry], days: &[String]) -> Vec<DaySummary> {
    days.iter()
        .map(|d| {
            let of_day: Vec<Entry> = entries.iter().filter(|e| e.created_at.starts_with(d.as_str())).cloned().collect();
            DaySummary { day: d.clone(), sales: sales_summary(&of_day) }
        })
        .collect()
}
