//! Spec §5: the structured form of one utterance. JSON field names follow the spec (snake_case).
//! Serde enforces the shape and enum values; `validate()` enforces value ranges.
use serde::{Deserialize, Serialize};

use crate::domain::{PaymentMethod, Source, Unit};
use crate::utils::time::Period;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    LogSale,
    LogExpense,
    LogUdhaar,
    SettleUdhaar,
    LogRestock,
    SetStock,
    SetReminder,
    Query,
    CorrectLast,
    /// "basmati 110", "tel ka rate 165 kar do" — owner updates selling rates.
    SetRate,
    Unknown,
}

impl Intent {
    pub const LEARNABLE: [Intent; 10] = [
        Intent::LogSale,
        Intent::LogExpense,
        Intent::LogUdhaar,
        Intent::SettleUdhaar,
        Intent::LogRestock,
        Intent::SetStock,
        Intent::SetReminder,
        Intent::Query,
        Intent::CorrectLast,
        Intent::SetRate,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueryMetric {
    TopItems,
    Sales,
    UdhaarTotal,
    Stock,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedItem {
    pub name: String,
    pub quantity: Option<f64>,
    pub unit: Option<Unit>,
    /// Selling rate per stock unit (from the catalogue, or just told by the owner).
    #[serde(default)]
    pub rate: Option<f64>,
    /// The unit `rate` is per (kg for "40 gram namak" sold loose; the stock unit otherwise).
    #[serde(default)]
    pub rate_unit: Option<Unit>,
    /// Packet item sold loose: `rate` is its loose price.
    #[serde(default)]
    pub loose: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomerRef {
    pub id: Option<String>,
    pub name_spoken: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReminderSpec {
    pub remind_on: Option<String>,
    pub stock_below: Option<f64>,
    pub item: Option<String>,
    pub customer_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuerySpec {
    pub metric: QueryMetric,
    pub period: Period,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedUtterance {
    pub intent: Intent,
    pub payment_method: Option<PaymentMethod>,
    pub amount: Option<f64>,
    pub items: Vec<ParsedItem>,
    pub customer: Option<CustomerRef>,
    pub supplier: Option<String>,
    pub reminder: Option<ReminderSpec>,
    pub query: Option<QuerySpec>,
    pub source: Source,
    pub confidence: f64,
    pub needs_confirmation: bool,
    pub confirmation_question: Option<String>,
}

impl ParsedUtterance {
    pub fn empty(intent: Intent) -> Self {
        Self {
            intent,
            payment_method: None,
            amount: None,
            items: Vec::new(),
            customer: None,
            supplier: None,
            reminder: None,
            query: None,
            source: Source::OwnerEntered,
            confidence: 0.0,
            needs_confirmation: true,
            confirmation_question: None,
        }
    }

    /// Value checks serde can't express. Returns every problem found.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if !(0.0..=1.0).contains(&self.confidence) {
            errors.push(format!("confidence {} outside 0..1", self.confidence));
        }
        if self.amount.is_some_and(|a| a < 0.0 || !a.is_finite()) {
            errors.push("amount must be a non-negative number".into());
        }
        for it in &self.items {
            if it.name.trim().is_empty() {
                errors.push("item name is empty".into());
            }
            if it.quantity.is_some_and(|q| q < 0.0 || !q.is_finite()) {
                errors.push(format!("quantity for {} must be non-negative", it.name));
            }
        }
        if let Some(day) = self.reminder.as_ref().and_then(|r| r.remind_on.as_deref())
            && chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").is_err()
        {
            errors.push(format!("remind_on {day} is not YYYY-MM-DD"));
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }
}
