//! Self-learning: what MunimJi learned from corrections, and undo.
//!   GET    /api/learning        → LearningSummary (first-try accuracy by day, recent lessons)
//!   DELETE /api/learning/{id}   → { forgotten }
use axum::extract::{Path, State};
use axum::Json;
use serde_json::{json, Value};

use crate::error::AppResult;
use crate::http::shop::Shop;
use crate::http::state::AppState;
use crate::services::learning::LearningSummary;

pub async fn summary(State(st): State<AppState>, shop: Shop) -> AppResult<Json<LearningSummary>> {
    Ok(Json(shop.services.learning.summary(&st.parser).await?))
}

pub async fn forget(State(st): State<AppState>, shop: Shop, Path(id): Path<String>) -> AppResult<Json<Value>> {
    Ok(Json(json!({ "forgotten": shop.services.learning.forget(&id, &st.parser).await? })))
}
