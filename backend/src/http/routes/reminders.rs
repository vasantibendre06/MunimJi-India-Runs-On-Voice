//! Reminders (owner-set only).
//!   GET  /api/reminders               all
//!   GET  /api/reminders/due           udhaar reminders whose day has come (with Hindi draft)
//!   POST /api/reminders/{id}/send     "bhej do" → WhatsApp (mock) "sent (mock)"
//!   POST /api/reminders/{id}/dismiss
use axum::extract::{Path};
use axum::Json;
use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::http::shop::Shop;
use crate::services::reminders::{ReminderView, SendResult};

pub async fn list(shop: Shop) -> AppResult<Json<Vec<ReminderView>>> {
    Ok(Json(shop.services.reminders.list().await?))
}

pub async fn due(shop: Shop) -> AppResult<Json<Vec<ReminderView>>> {
    Ok(Json(shop.services.reminders.due().await?))
}

pub async fn send(shop: Shop, Path(id): Path<String>) -> AppResult<Json<SendResult>> {
    shop.services.reminders.send(&id).await?.map(Json).ok_or_else(|| AppError::NotFound(format!("reminder {id}")))
}

pub async fn dismiss(shop: Shop, Path(id): Path<String>) -> AppResult<Json<Value>> {
    if shop.services.reminders.dismiss(&id).await? { Ok(Json(json!({ "ok": true }))) } else { Err(AppError::NotFound(format!("reminder {id}"))) }
}
