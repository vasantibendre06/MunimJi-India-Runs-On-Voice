//! What the app sends after the owner says "haan": the parsed utterance plus the small context
//! services need (Hindi names for speech, the UPI payment being tagged, a note).
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::parsed::ParsedUtterance;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CommitContext {
    pub pending_txn_id: Option<String>,
    pub note: Option<String>,
    pub customer_name_hi: Option<String>,
    pub item_names_hi: HashMap<String, String>,
    /// Rates the owner told while making this entry ("Basmati ka rate?" → "100"): saved with it.
    pub new_rates: HashMap<String, f64>,
    /// New product types spoken in this entry: item ("shahnai chawal") → family ("chawal").
    pub new_types: HashMap<String, String>,
    /// Loose prices told for packet items sold by weight/volume: item → (₹ per unit, kg or litre).
    #[serde(default)]
    pub new_loose_rates: HashMap<String, (f64, crate::domain::Unit)>,
    /// Discount given (₹), asked before saving a sale ("Koi discount diya?").
    #[serde(default)]
    pub discount: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRequest {
    pub parsed: ParsedUtterance,
    /// Client-generated; the same key never writes twice (offline sync relies on this).
    pub idempotency_key: String,
    #[serde(default)]
    pub context: CommitContext,
}

impl CommitRequest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = self.parsed.validate().err().unwrap_or_default();
        let len = self.idempotency_key.len();
        if !(8..=100).contains(&len) {
            errors.push("idempotencyKey must be 8-100 characters".into());
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }
}
