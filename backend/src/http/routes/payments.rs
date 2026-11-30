//! Simulated UPI (replaces a real UPI integration for the prototype).
//!   POST /api/payments/simulate   { amount?, txnId? } → { payment, duplicate, prompt }
//!   GET  /api/payments/pending    payments not yet described
use axum::Json;
use serde::Deserialize;

use crate::domain::Payment;
use crate::error::AppResult;
use crate::http::shop::Shop;
use crate::services::payments::{SimulateInput, SimulatedPayment};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SimulateBody {
    pub amount: Option<f64>,
    /// Re-send the same txnId to demo duplicate handling.
    pub txn_id: Option<String>,
}

pub async fn simulate(shop: Shop, body: Option<Json<SimulateBody>>) -> AppResult<Json<SimulatedPayment>> {
    let b = body.map(|Json(b)| b).unwrap_or_default();
    Ok(Json(shop.services.payments.simulate(SimulateInput { amount: b.amount, txn_id: b.txn_id, payer_vpa: None }).await?))
}

pub async fn pending(shop: Shop) -> AppResult<Json<Vec<Payment>>> {
    Ok(Json(shop.services.payments.pending().await?))
}
