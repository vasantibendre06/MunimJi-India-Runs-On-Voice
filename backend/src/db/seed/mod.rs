//! Loads the demo shop: customers, item shelf, two weeks of history.
mod customers;
mod history;
mod items;

pub use customers::SEED_CUSTOMERS;
pub use history::generate_history;
pub use items::{SeedItem, SEED_ITEMS};

use crate::domain::{Customer, StockItem};
use crate::utils::time::ist_day;
use crate::repositories::Repos;
use crate::utils::time::ist_timestamp;

const SEED: u32 = 42;

/// Writes all demo records. Returns the number of entries created.
pub async fn seed_demo_data(repos: &Repos) -> anyhow::Result<usize> {
    let now = ist_timestamp();
    let history = generate_history(SEED);
    let mut items = Vec::new();

    for (id, name, name_hi, phone) in SEED_CUSTOMERS {
        let c = Customer { id: (*id).into(), name: (*name).into(), name_hi: Some((*name_hi).into()), phone: Some((*phone).into()), created_at: now.clone(), aliases: vec![] };
        items.push(repos.customers.to_item(&c)?);
    }
    for it in catalogue(Some(ist_day(-1))) {
        items.push(repos.stock.to_item(&it)?);
    }
    for e in &history {
        items.push(repos.entries.to_item(e)?);
        // Guards so seeded idempotency keys behave like real ones.
        if let Some(key) = &e.idempotency_key {
            items.push(repos.entries.guard_item(key, &e.id));
        }
    }
    repos.ctx.batch_put(items).await?;
    Ok(history.len())
}

/// The demo shop's catalogue as records (also used by the eval/debug tools and model training).
pub fn catalogue(rate_on: Option<String>) -> Vec<StockItem> {
    SEED_ITEMS.iter().map(|s| s.to_stock_item(rate_on.clone())).collect()
}

/// The demo shop's customers as records.
pub fn customers() -> Vec<Customer> {
    SEED_CUSTOMERS
        .iter()
        .map(|(id, name, name_hi, phone)| Customer { id: (*id).into(), name: (*name).into(), name_hi: Some((*name_hi).into()), phone: Some((*phone).into()), created_at: String::new(), aliases: vec![] })
        .collect()
}

pub async fn is_empty(repos: &Repos) -> anyhow::Result<bool> {
    Ok(repos.customers.all().await?.is_empty())
}
