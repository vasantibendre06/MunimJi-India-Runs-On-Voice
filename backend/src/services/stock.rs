//! Stock levels, 14-day average use, and warnings for items the owner asked to watch.
use std::collections::HashMap;

use chrono::Duration;
use serde::Serialize;

use crate::domain::{EntryItem, EntryType, ReminderKind, ReminderStatus, StockItem, Unit};
use crate::repositories::{Repos, WriteOp};
use crate::utils::format::round2;
use crate::utils::time::ist_timestamp_at;
use crate::utils::units::to_stock_unit;

const AVERAGE_WINDOW_DAYS: i64 = 14;
const WARN_WITHIN_DAYS: f64 = 3.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockView {
    #[serde(flatten)]
    pub item: StockItem,
    pub days_left: Option<f64>,
    pub watched: bool,
    pub stock_below: Option<f64>,
    pub low: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StockAlert {
    pub item: String,
    pub show: String,
    pub say: String,
    /// English (app language English).
    pub en: String,
}

/// An item line plus its Hindi name (used when a restock creates a new stock row).
#[derive(Debug, Clone)]
pub struct StockLine {
    pub name: String,
    pub name_hi: Option<String>,
    pub quantity: Option<f64>,
    pub unit: Option<Unit>,
}

impl From<&EntryItem> for StockLine {
    fn from(it: &EntryItem) -> Self {
        Self { name: it.name.clone(), name_hi: None, quantity: it.quantity, unit: it.unit }
    }
}

/// One line per item: a DynamoDB transaction may touch each record only once.
fn merge_by_name(lines: &[StockLine]) -> Vec<StockLine> {
    let mut out: Vec<StockLine> = Vec::new();
    for l in lines {
        match out.iter_mut().find(|o| o.name == l.name) {
            Some(prev) => {
                if let (Some(a), Some(b)) = (prev.quantity, l.quantity)
                    && prev.unit == l.unit
                {
                    prev.quantity = Some(a + b);
                }
            }
            None => out.push(l.clone()),
        }
    }
    out
}

fn days_hi(d: i64) -> String {
    match d {
        1 => "एक दिन".into(),
        2 => "दो दिन".into(),
        3 => "तीन दिन".into(),
        n => format!("{n} दिन"),
    }
}

#[derive(Clone)]
pub struct StockService {
    repos: Repos,
}

impl StockService {
    pub fn new(repos: Repos) -> Self {
        Self { repos }
    }

    /// Ops moving stock by sign × quantity (converted to the stock unit, clamped at zero).
    /// Items without a stock row (services like "shirt silai") are skipped unless `create_missing`.
    pub async fn plan_adjust(&self, lines: &[StockLine], sign: f64, create_missing: bool) -> anyhow::Result<Vec<WriteOp>> {
        self.plan_adjust_with_rates(lines, sign, create_missing, &std::collections::HashMap::new(), "").await
    }

    /// Like `plan_adjust`, but items in `rates` get their new rate in the same update.
    /// Returns ops; items in `rates` that had no stock move are NOT included (caller sets those).
    pub async fn plan_adjust_with_rates(
        &self,
        lines: &[StockLine],
        sign: f64,
        create_missing: bool,
        rates: &std::collections::HashMap<String, f64>,
        rate_on: &str,
    ) -> anyhow::Result<Vec<WriteOp>> {
        let mut ops = Vec::new();
        for l in merge_by_name(lines) {
            let Some(q) = l.quantity else { continue };
            match self.repos.stock.by_item(&l.name).await? {
                None if create_missing && sign > 0.0 => {
                    let mut s = StockItem::new(l.name.clone(), l.unit.unwrap_or(Unit::Pcs));
                    s.name_hi = l.name_hi.clone();
                    s.quantity = q;
                    ops.push(self.repos.stock.put_op(&s)?);
                }
                // Sold an item the shop never listed, with its price: add it to the catalogue with that
                // rate (and a rate-history row), so next time its price is known.
                None if sign < 0.0 && rates.contains_key(&l.name) => {
                    let rate = rates[&l.name];
                    let unit = l.unit.unwrap_or(Unit::Pcs);
                    let mut s = StockItem::new(l.name.clone(), unit);
                    s.name_hi = l.name_hi.clone();
                    s.rate = Some(rate);
                    s.rate_on = Some(rate_on.to_string());
                    ops.push(self.repos.stock.put_op(&s)?);
                    let at = crate::utils::time::ist_timestamp();
                    ops.push(self.repos.rates.put_op(&crate::domain::RateChange { item: l.name.clone(), rate, unit, previous: None, on: rate_on.to_string(), at })?);
                }
                None => {}
                Some(row) => {
                    let Some(converted) = to_stock_unit(Some(q), l.unit, row.unit) else { continue };
                    let delta = if sign > 0.0 { converted } else { -converted.min(row.quantity) };
                    match rates.get(&l.name) {
                        Some(rate) => ops.push(self.repos.stock.add_quantity_and_rate_op(&l.name, round2(delta), *rate, rate_on)?),
                        None if delta != 0.0 => ops.push(self.repos.stock.add_quantity_op(&l.name, round2(delta))?),
                        None => {}
                    }
                }
            }
        }
        Ok(ops)
    }

    pub async fn plan_set(&self, lines: &[StockLine]) -> anyhow::Result<Vec<WriteOp>> {
        let mut ops = Vec::new();
        for l in merge_by_name(lines) {
            match self.repos.stock.by_item(&l.name).await? {
                None => {
                    let mut s = StockItem::new(l.name.clone(), l.unit.unwrap_or(Unit::Pcs));
                    s.name_hi = l.name_hi.clone();
                    s.quantity = l.quantity.unwrap_or(0.0);
                    ops.push(self.repos.stock.put_op(&s)?);
                }
                Some(row) => {
                    let q = to_stock_unit(l.quantity, l.unit, row.unit).or(l.quantity).unwrap_or(0.0);
                    ops.push(self.repos.stock.set_quantity_op(&l.name, q)?);
                }
            }
        }
        Ok(ops)
    }

    /// avgDailyUse = units sold over the last 14 days / 14.
    pub async fn recompute_averages(&self) -> anyhow::Result<()> {
        let from = ist_timestamp_at(Duration::days(-AVERAGE_WINDOW_DAYS));
        let to = ist_timestamp_at(Duration::days(1));
        let stock = self.repos.stock.all().await?;
        let entries = self.repos.entries.between(&from, &to).await?;
        let unit_of: HashMap<&str, Unit> = stock.iter().map(|s| (s.item.as_str(), s.unit)).collect();
        let mut used: HashMap<String, f64> = HashMap::new();
        for e in entries.iter().filter(|e| e.kind == EntryType::Sale && e.is_active()) {
            for it in &e.items {
                let Some(unit) = unit_of.get(it.name.as_str()) else { continue };
                if let Some(q) = to_stock_unit(it.quantity, it.unit, *unit) {
                    *used.entry(it.name.clone()).or_default() += q;
                }
            }
        }
        for s in &stock {
            let avg = round2(used.get(&s.item).copied().unwrap_or(0.0) / AVERAGE_WINDOW_DAYS as f64);
            self.repos.stock.set_avg_daily_use(&s.item, avg).await?;
        }
        Ok(())
    }

    pub async fn list(&self) -> anyhow::Result<Vec<StockView>> {
        let reminders = self.repos.reminders.all().await?;
        let watches: HashMap<String, Option<f64>> = reminders
            .into_iter()
            .filter(|r| r.kind == ReminderKind::Stock && r.status == ReminderStatus::Pending)
            .filter_map(|r| r.item.map(|i| (i, r.stock_below)))
            .collect();
        let mut out: Vec<StockView> = self
            .repos
            .stock
            .all()
            .await?
            .into_iter()
            .map(|s| {
                let days_left = (s.avg_daily_use > 0.0).then(|| (s.quantity / s.avg_daily_use * 10.0).round() / 10.0);
                let watch = watches.get(&s.item);
                let stock_below = watch.copied().flatten();
                let below = stock_below.is_some_and(|b| s.quantity < b);
                let running_out = days_left.is_some_and(|d| d <= WARN_WITHIN_DAYS);
                StockView { low: watch.is_some() && (below || running_out), watched: watch.is_some(), stock_below, days_left, item: s }
            })
            .collect();
        out.sort_by(|a, b| a.item.item.cmp(&b.item.item));
        Ok(out)
    }

    /// Only watched items warn ("Tel kam ho toh bata dena"); otherwise MunimJi stays quiet.
    pub async fn alerts(&self) -> anyhow::Result<Vec<StockAlert>> {
        Ok(self
            .list()
            .await?
            .into_iter()
            .filter(|s| s.low)
            .map(|s| {
                let it = &s.item;
                let label = it.name_hi.clone().unwrap_or_else(|| it.item.clone());
                let name_en = crate::utils::english::item_en(&it.item);
                if let Some(b) = s.stock_below.filter(|b| it.quantity < *b) {
                    return StockAlert {
                        item: it.item.clone(),
                        show: format!("{} {b} {} se kam reh gaya ({} {}).", it.item, it.unit.as_str(), round2(it.quantity), it.unit.as_str()),
                        say: format!("{label} {b} से कम रह गया।"),
                        en: format!("{name_en} is below {b} {} ({} {} left).", it.unit.as_str(), round2(it.quantity), it.unit.as_str()),
                    };
                }
                let d = s.days_left.unwrap_or(0.0).round().max(0.0) as i64;
                if d == 0 {
                    StockAlert { item: it.item.clone(), show: format!("{} aaj hi khatam ho jayega.", it.item), say: format!("{label} आज ही खत्म हो जाएगा।"), en: format!("{name_en} will run out today.") }
                } else {
                    StockAlert { item: it.item.clone(), show: format!("{} {d} din mein khatam hoga.", it.item), say: format!("{label} {} में खत्म होगा।", days_hi(d)), en: format!("{name_en} will run out in {d} days.") }
                }
            })
            .collect())
    }
}
