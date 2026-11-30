//! Dashboard and ledger views. All numbers come from `calc` over stored entries.
use std::collections::HashMap;

use serde::Serialize;

use super::calc::{self, Bucket, DaySummary, SalesSummary, TopItem};
use super::udhaar::UdhaarService;
use crate::domain::Entry;
use crate::repositories::Repos;
use crate::utils::time::{add_days, ist_day, period_range, Period};

const TREND_DAYS: i64 = 14;

#[derive(Debug, Serialize)]
pub struct UdhaarBrief {
    pub id: String,
    pub name: String,
    pub balance: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub period: Period,
    pub sales: SalesSummary,
    pub expenses: f64,
    pub settlements: f64,
    pub top_items: Vec<TopItem>,
    pub busy_hours: Vec<Bucket>,
    pub busy_days: Vec<Bucket>,
    /// Always the last 14 days, whatever the selected period.
    pub daily: Vec<DaySummary>,
    pub udhaar_total: f64,
    pub udhaar: Vec<UdhaarBrief>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerRow {
    #[serde(flatten)]
    pub entry: Entry,
    pub customer_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LedgerTotals {
    pub sales: SalesSummary,
    pub expenses: f64,
    pub settlements: f64,
}

#[derive(Debug, Serialize)]
pub struct Ledger {
    pub period: Period,
    pub rows: Vec<LedgerRow>,
    pub totals: LedgerTotals,
}

#[derive(Clone)]
pub struct ReportsService {
    repos: Repos,
    udhaar: UdhaarService,
}

impl ReportsService {
    pub fn new(repos: Repos, udhaar: UdhaarService) -> Self {
        Self { repos, udhaar }
    }

    pub async fn entries_in(&self, period: Period) -> anyhow::Result<Vec<Entry>> {
        let (from, to) = period_range(period, &ist_day(0));
        self.repos.entries.between(&from, &to).await
    }

    pub async fn dashboard(&self, period: Period) -> anyhow::Result<Dashboard> {
        let entries = self.entries_in(period).await?;
        let today = ist_day(0);
        let trend_from = add_days(&today, -(TREND_DAYS - 1));
        let trend = self.repos.entries.between(&format!("{trend_from} 00:00:00"), &format!("{} 00:00:00", add_days(&today, 1))).await?;
        let days: Vec<String> = (0..TREND_DAYS).map(|i| add_days(&trend_from, i)).collect();
        let credit = self.udhaar.total().await?;
        Ok(Dashboard {
            period,
            sales: calc::sales_summary(&entries),
            expenses: calc::expenses(&entries),
            settlements: calc::settlements(&entries),
            top_items: calc::top_items(&entries, 5),
            busy_hours: calc::by_hour(&entries),
            busy_days: calc::by_weekday(&entries),
            daily: calc::by_day(&trend, &days),
            udhaar_total: credit.total,
            udhaar: credit
                .customers
                .into_iter()
                .map(|c| UdhaarBrief { id: c.customer.id, name: c.customer.name, balance: c.balance })
                .collect(),
        })
    }

    /// Every row in the period (including reversed ones), newest first, plus the same totals as the dashboard.
    pub async fn ledger(&self, period: Period) -> anyhow::Result<Ledger> {
        let entries = self.entries_in(period).await?;
        let names: HashMap<String, String> = self.repos.customers.all().await?.into_iter().map(|c| (c.id, c.name)).collect();
        let totals = LedgerTotals {
            sales: calc::sales_summary(&entries),
            expenses: calc::expenses(&entries),
            settlements: calc::settlements(&entries),
        };
        let rows = entries
            .into_iter()
            .rev()
            .map(|e| LedgerRow { customer_name: e.customer_id.as_ref().and_then(|id| names.get(id).cloned()), entry: e })
            .collect();
        Ok(Ledger { period, rows, totals })
    }
}
