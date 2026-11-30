//! Editing the shop's item list from the Stock screen: rename, Hindi name, unit, rate.
//! Renaming moves the record to its new name and keeps the old name as an alias (so it is still
//! recognised when spoken). Renaming onto an existing item MERGES them (stock added, aliases kept).
//! A unit change within one measure converts the stock (500 g → 0.5 kg); the rate number is kept
//! as the price per the NEW unit. Old bills keep their snapshot names and prices.
use serde::Deserialize;

use crate::domain::{RateChange, StockItem, Unit};
use crate::error::{AppError, AppResult};
use crate::repositories::Repos;
use crate::utils::time::{ist_day, ist_timestamp};
use crate::utils::units::to_stock_unit;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemEdit {
    pub name: Option<String>,
    pub name_hi: Option<String>,
    pub unit: Option<Unit>,
    pub rate: Option<f64>,
    /// Spoken names to forget (e.g. a wrong one saved by mistake).
    #[serde(default)]
    pub remove_aliases: Vec<String>,
}

#[derive(Clone)]
pub struct CatalogueService {
    repos: Repos,
}

impl CatalogueService {
    pub fn new(repos: Repos) -> Self {
        Self { repos }
    }

    pub async fn edit(&self, item: &str, e: &ItemEdit) -> AppResult<StockItem> {
        let Some(mut s) = self.repos.stock.by_item(item).await? else {
            return Err(AppError::NotFound(format!("item {item}")));
        };
        let today = ist_day(0);
        let now = ist_timestamp();
        let mut ops = Vec::new();

        s.aliases.retain(|a| !e.remove_aliases.contains(a));
        if let Some(hi) = e.name_hi.as_deref().map(str::trim).filter(|h| !h.is_empty()) {
            s.name_hi = Some(hi.to_string());
        }
        if let Some(u) = e.unit.filter(|u| *u != s.unit) {
            if let Some(q) = to_stock_unit(Some(s.quantity), Some(s.unit), u) {
                s.quantity = round3(q);
                s.avg_daily_use = to_stock_unit(Some(s.avg_daily_use), Some(s.unit), u).map(round3).unwrap_or(0.0);
            } else {
                s.avg_daily_use = 0.0; // pack ↔ kg can't convert: keep the count, reset the average
            }
            s.unit = u;
            s.rate_on = Some(today.clone());
        }
        let new_name = e.name.as_deref().map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty() && n != item);
        let target_name = new_name.clone().unwrap_or_else(|| s.item.clone());
        if let Some(r) = e.rate.filter(|r| *r > 0.0 && s.rate != Some(*r)) {
            ops.push(self.repos.rates.put_op(&RateChange { item: target_name.clone(), rate: r, unit: s.unit, previous: s.rate, on: today.clone(), at: now })?);
            s.rate = Some(r);
            s.rate_on = Some(today.clone());
        }

        let saved = match new_name {
            None => s,
            Some(name) => {
                let old_names: Vec<String> = std::iter::once(s.item.clone()).chain(s.aliases.iter().cloned()).collect();
                ops.push(self.repos.stock.delete_op(&s.item)?);
                match self.repos.stock.by_item(&name).await? {
                    // Same thing saved twice ("dazen aam" → "aam"): merge into the existing item.
                    Some(mut target) => {
                        target.quantity = round3(target.quantity + to_stock_unit(Some(s.quantity), Some(s.unit), target.unit).unwrap_or(0.0));
                        for a in old_names {
                            if !target.aliases.contains(&a) && a != target.item {
                                target.aliases.push(a);
                            }
                        }
                        if target.rate.is_none() {
                            target.rate = s.rate;
                            target.rate_on = s.rate_on.clone();
                        }
                        target
                    }
                    None => {
                        s.item = name;
                        for a in old_names {
                            if !s.aliases.contains(&a) && a != s.item {
                                s.aliases.push(a); // still recognised by its old spelling
                            }
                        }
                        s
                    }
                }
            }
        };
        ops.push(self.repos.stock.put_op(&saved)?);
        self.repos.commit(ops).await.map_err(|e| AppError::internal(anyhow::anyhow!("{e}")))?;
        Ok(saved)
    }
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}
