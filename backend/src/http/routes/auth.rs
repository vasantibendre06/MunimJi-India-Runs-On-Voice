//! Sign in / sign out and the shop profile.
//!   POST /api/auth/otp      { phone }          → { phone, expiresIn, devCode? }   (demo: code shown)
//!   POST /api/auth/verify   { phone, code }    → { token, shopId, phone, newShop, profile? }
//!   POST /api/auth/logout                       (signed in) ends this device's session
//!   GET  /api/me                                (signed in) → { phone, shopId, profile? }
//!   PUT  /api/profile       { ownerName, shopName, address, locality, shopType } → profile
use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::domain::ShopProfile;
use crate::error::AppResult;
use crate::http::shop::Shop;
use crate::http::state::AppState;
use crate::services::auth::{OtpSent, SignedIn};
use crate::services::profile::ProfileInput;

#[derive(Deserialize)]
pub struct OtpBody {
    pub phone: String,
}

pub async fn request_otp(State(st): State<AppState>, Json(body): Json<OtpBody>) -> AppResult<Json<OtpSent>> {
    Ok(Json(st.auth.request_otp(&body.phone).await?))
}

#[derive(Deserialize)]
pub struct VerifyBody {
    pub phone: String,
    pub code: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyResponse {
    #[serde(flatten)]
    pub signed_in: SignedIn,
    /// None → show the shop details form.
    pub profile: Option<ShopProfile>,
}

pub async fn verify(State(st): State<AppState>, Json(body): Json<VerifyBody>) -> AppResult<Json<VerifyResponse>> {
    let signed_in = st.auth.verify(&body.phone, &body.code).await?;
    let (repos, _) = Shop::scope(&st, &signed_in.shop_id, &st.config.shop_name);
    let profile = repos.profile.get().await?;
    Ok(Json(VerifyResponse { signed_in, profile }))
}

pub async fn logout(State(st): State<AppState>, shop: Shop) -> AppResult<Json<Value>> {
    st.auth.sign_out(&shop.token).await?;
    if let Ok(mut c) = st.sessions.write() {
        c.remove(&shop.token);
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn me(shop: Shop) -> AppResult<Json<Value>> {
    let profile = shop.services.profile.get().await?;
    Ok(Json(json!({ "phone": shop.phone, "shopId": shop.id, "profile": profile })))
}

pub async fn save_profile(State(st): State<AppState>, shop: Shop, Json(body): Json<ProfileInput>) -> AppResult<Json<ShopProfile>> {
    let p = shop.services.profile.save(&shop.phone, body).await?;
    if let Ok(mut c) = st.shop_names.write() {
        c.insert(shop.id.clone(), p.shop_name.clone()); // bills now carry the new name
    }
    Ok(Json(p))
}
