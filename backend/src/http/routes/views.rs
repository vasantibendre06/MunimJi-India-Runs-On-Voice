//! Read-only screens.
//!   GET /api/context              customers + catalogue
//!   GET /api/ledger?period=       all rows (incl. reversed) + totals
//!   GET /api/dashboard?period=    sales, UPI vs cash, top items, busy hours/days, udhaar, expenses
//!   GET /api/udhaar               balances per customer
//!   GET /api/stock                levels, days left, watched
//!   GET /api/stock/alerts         warnings for watched items
use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::domain::{Customer, StockItem};
use crate::error::AppResult;
use crate::http::shop::Shop;
use crate::http::state::AppState;
use crate::services::reports::{Dashboard, Ledger};
use crate::services::stock::{StockAlert, StockView};
use crate::services::udhaar::UdhaarRow;
use crate::utils::time::Period;

#[derive(Deserialize)]
pub struct PeriodQuery {
    pub period: Option<Period>,
}

#[derive(Serialize)]
pub struct ShopContext {
    pub customers: Vec<Customer>,
    pub items: Vec<StockItem>,
    pub shop_name: String,
}

pub async fn context(State(st): State<AppState>, shop: Shop) -> AppResult<Json<ShopContext>> {
    let (customers, items) = shop.context().await?;
    Ok(Json(ShopContext { customers, items, shop_name: st.config.shop_name.clone() }))
}

pub async fn ledger(shop: Shop, Query(q): Query<PeriodQuery>) -> AppResult<Json<Ledger>> {
    Ok(Json(shop.services.reports.ledger(q.period.unwrap_or(Period::Today)).await?))
}

pub async fn dashboard(shop: Shop, Query(q): Query<PeriodQuery>) -> AppResult<Json<Dashboard>> {
    Ok(Json(shop.services.reports.dashboard(q.period.unwrap_or(Period::Week)).await?))
}

pub async fn udhaar(shop: Shop) -> AppResult<Json<Vec<UdhaarRow>>> {
    Ok(Json(shop.services.udhaar.list().await?))
}

pub async fn stock(shop: Shop) -> AppResult<Json<Vec<StockView>>> {
    Ok(Json(shop.services.stock.list().await?))
}

/// POST /api/stock/{item}/edit  { name?, nameHi?, unit?, rate? } — Stock screen: rename / fix an item.
pub async fn edit_item(
    shop: Shop,
    axum::extract::Path(item): axum::extract::Path<String>,
    Json(body): Json<crate::services::catalogue::ItemEdit>,
) -> AppResult<Json<crate::domain::StockItem>> {
    Ok(Json(shop.services.catalogue.edit(&item, &body).await?))
}

pub async fn stock_alerts(shop: Shop) -> AppResult<Json<Vec<StockAlert>>> {
    Ok(Json(shop.services.stock.alerts().await?))
}
