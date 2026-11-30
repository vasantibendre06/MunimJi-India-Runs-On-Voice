//! Bills.
//!   GET  /api/bills?limit=            newest first
//!   GET  /api/bills/{no}              bill JSON
//!   GET  /api/bills/{no}/receipt      text/plain, 32 columns (thermal printer)
//!   GET  /api/bills/{no}/html         text/html (PDF / share)
//!   POST /api/bills/{no}/deliver      { channel: print|whatsapp|sms|pdf, to? } → logged; WhatsApp/SMS mocked
use axum::extract::{Path, Query};
use axum::http::header;
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;

use crate::domain::{Bill, DeliveryChannel};
use crate::error::{AppError, AppResult};
use crate::http::shop::Shop;
use crate::services::bills::DeliveryResult;

#[derive(Deserialize)]
pub struct ListQuery {
    pub limit: Option<usize>,
}

async fn find(shop: &Shop, no: &str) -> AppResult<Bill> {
    shop.services.bills.get(no).await?.ok_or_else(|| AppError::NotFound(format!("bill {no}")))
}

pub async fn list(shop: Shop, Query(q): Query<ListQuery>) -> AppResult<Json<Vec<Bill>>> {
    Ok(Json(shop.services.bills.list(q.limit.unwrap_or(100)).await?))
}

pub async fn get(shop: Shop, Path(no): Path<String>) -> AppResult<Json<Bill>> {
    Ok(Json(find(&shop, &no).await?))
}

pub async fn receipt(shop: Shop, Path(no): Path<String>) -> AppResult<impl IntoResponse> {
    let b = find(&shop, &no).await?;
    Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], shop.services.bills.receipt_text(&b)))
}

pub async fn html(shop: Shop, Path(no): Path<String>) -> AppResult<impl IntoResponse> {
    let b = find(&shop, &no).await?;
    Ok(([(header::CONTENT_TYPE, "text/html; charset=utf-8")], shop.services.bills.html(&b)))
}

#[derive(Deserialize)]
pub struct DeliverBody {
    pub channel: DeliveryChannel,
    pub to: Option<String>,
}

pub async fn deliver(shop: Shop, Path(no): Path<String>, Json(body): Json<DeliverBody>) -> AppResult<Json<DeliveryResult>> {
    let b = find(&shop, &no).await?;
    Ok(Json(shop.services.bills.deliver(&b, body.channel, body.to).await?))
}
