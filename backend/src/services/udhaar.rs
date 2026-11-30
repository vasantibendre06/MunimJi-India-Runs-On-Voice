//! Udhaar (credit) balances, always derived from entries: credit sales minus settlements.
use serde::Serialize;

use crate::domain::{CreditStatus, Customer, Entry, EntryType};
use crate::repositories::Repos;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UdhaarRow {
    #[serde(flatten)]
    pub customer: Customer,
    pub balance: f64,
    pub last_credit: Option<String>,
    pub last_payment: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UdhaarTotal {
    pub total: f64,
    pub customers: Vec<UdhaarRow>,
}

fn is_credit_sale(e: &Entry) -> bool {
    e.kind == EntryType::Sale && e.credit_status == Some(CreditStatus::Credit)
}

/// Credit sales add to what a customer owes; settlements reduce it. Reversed entries don't count.
pub fn balance_of(entries: &[Entry]) -> f64 {
    entries
        .iter()
        .filter(|e| e.is_active())
        .map(|e| match (e.kind, e.amount) {
            (EntryType::Settlement, Some(a)) => -a,
            (_, Some(a)) if is_credit_sale(e) => a,
            _ => 0.0,
        })
        .sum()
}

#[derive(Clone)]
pub struct UdhaarService {
    repos: Repos,
}

impl UdhaarService {
    pub fn new(repos: Repos) -> Self {
        Self { repos }
    }

    pub async fn balance(&self, customer_id: &str) -> anyhow::Result<f64> {
        Ok(balance_of(&self.repos.entries.for_customer(customer_id).await?))
    }

    pub async fn list(&self) -> anyhow::Result<Vec<UdhaarRow>> {
        let mut rows = Vec::new();
        for c in self.repos.customers.all().await? {
            let entries: Vec<Entry> = self.repos.entries.for_customer(&c.id).await?.into_iter().filter(Entry::is_active).collect();
            let last = |pred: fn(&Entry) -> bool| entries.iter().filter(|e| pred(e)).map(|e| e.created_at.clone()).max();
            rows.push(UdhaarRow {
                balance: balance_of(&entries),
                last_credit: last(is_credit_sale),
                last_payment: last(|e| e.kind == EntryType::Settlement),
                customer: c,
            });
        }
        rows.sort_by(|a, b| b.balance.total_cmp(&a.balance).then_with(|| a.customer.name.cmp(&b.customer.name)));
        Ok(rows)
    }

    pub async fn total(&self) -> anyhow::Result<UdhaarTotal> {
        let customers: Vec<UdhaarRow> = self.list().await?.into_iter().filter(|c| c.balance > 0.0).collect();
        Ok(UdhaarTotal { total: customers.iter().map(|c| c.balance).sum(), customers })
    }
}
