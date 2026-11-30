//! Health and demo controls.
//!   GET  /health
//!   POST /api/admin/reset   demo shop only: clear its data and load the demo data again
use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

use crate::db::keys;
use crate::db::seed::seed_demo_data;
use crate::domain::Spoken;
use crate::error::{AppError, AppResult};
use crate::http::shop::Shop;
use crate::http::state::AppState;

pub async fn health() -> Json<Value> {
    Json(json!({ "ok": true, "service": "munimji" }))
}

/// Only the demo shop can be reset (a real shop's data is never wiped by this button).
pub async fn reset(State(st): State<AppState>, shop: Shop) -> AppResult<Json<Value>> {
    if shop.id != st.config.shop_id {
        let show = "Ye sirf demo dukaan ke liye hai.";
        return Err(AppError::bad_request("not_demo", show, Some(Spoken::new(show, "ये सिर्फ़ डेमो दुकान के लिए है।").en("This is only for the demo shop."))));
    }
    shop.repos.ctx.clear_partition(&[keys::PROFILE]).await?;
    let entries = seed_demo_data(&shop.repos).await?;
    shop.services.stock.recompute_averages().await?;
    shop.services.learning.reload(&st.parser).await.ok();
    Ok(Json(json!({ "ok": true, "entries": entries })))
}
