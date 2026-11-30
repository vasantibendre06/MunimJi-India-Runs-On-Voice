//! Rates.
//!   GET  /api/rates                    today's rate card (daily reminder) + spoken prompt
//!   POST /api/rates/confirm            "sab theek" — unchanged rates count as checked today
//!   POST /api/rates/save               { rates: [{item, rate}] } — morning rate screen: save changes, confirm the rest
//!   GET  /api/rates/history?item=      rate changes (all, or one item)
//! Changing a rate is a spoken entry ("basmati 110") → /api/nlp/parse → /api/entries.
use axum::extract::{Query};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::domain::RateChange;
use crate::error::AppResult;
use crate::http::shop::Shop;
use crate::services::rates::RateCard;

pub async fn card(shop: Shop) -> AppResult<Json<RateCard>> {
    Ok(Json(shop.services.rates.card().await?))
}

pub async fn confirm(shop: Shop) -> AppResult<Json<Value>> {
    let n = shop.services.rates.confirm_all().await?;
    Ok(Json(json!({ "ok": true, "confirmed": n, "message": { "show": "Theek hai, aaj ke rate wahi hain.", "say": "ठीक है, आज के रेट वही हैं।" } })))
}

#[derive(Deserialize)]
pub struct RateInput {
    pub item: String,
    pub rate: f64,
}

#[derive(Deserialize)]
pub struct SaveBody {
    pub rates: Vec<RateInput>,
}

pub async fn save(shop: Shop, Json(body): Json<SaveBody>) -> AppResult<Json<Value>> {
    let rates: Vec<(String, f64)> = body.rates.into_iter().map(|r| (r.item, r.rate)).collect();
    let (changed, _) = shop.services.rates.save_today(&rates).await?;
    let show = if changed == 0 { "Theek hai, aaj ke rate wahi hain.".to_string() } else { format!("{changed} rate badle, baaki wahi. Aaj ke rate save ho gaye.") };
    let say = if changed == 0 { "ठीक है, आज के रेट वही हैं।".to_string() } else { format!("{changed} रेट बदले, बाकी वही। आज के रेट सेव हो गए।") };
    Ok(Json(json!({ "ok": true, "changed": changed, "message": { "show": show, "say": say } })))
}

#[derive(Deserialize)]
pub struct HistoryQuery {
    pub item: Option<String>,
}

pub async fn history(shop: Shop, Query(q): Query<HistoryQuery>) -> AppResult<Json<Vec<RateChange>>> {
    Ok(Json(shop.services.rates.history(q.item.as_deref()).await?))
}
