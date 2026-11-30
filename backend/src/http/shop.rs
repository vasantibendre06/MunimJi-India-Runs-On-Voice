//! The signed-in shop, taken from the request's `Authorization: Bearer <token>`. Every shop route
//! receives it and uses ONLY this shop's repositories/services (one mobile number = one shop's data).
//! Sessions and shop names are cached in memory; repositories are cheap handles built per request.
use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use super::state::AppState;
use crate::domain::{Customer, StockItem};
use crate::error::AppError;
use crate::repositories::Repos;
use crate::services::Services;

pub struct Shop {
    pub id: String,
    pub phone: String,
    pub token: String,
    pub repos: Repos,
    pub services: Services,
}

impl Shop {
    /// The shop's customers and catalogue, needed by every parse.
    pub async fn context(&self) -> anyhow::Result<(Vec<Customer>, Vec<StockItem>)> {
        let (c, i) = tokio::try_join!(self.repos.customers.all(), self.repos.stock.all())?;
        Ok((c, i))
    }

    /// Build a shop scope directly (startup jobs, tests).
    pub fn scope(st: &AppState, shop_id: &str, shop_name: &str) -> (Repos, Services) {
        let repos = Repos::new(st.db.clone(), &st.config.dynamo.table, shop_id);
        let services = Services::new(repos.clone(), shop_name);
        (repos, services)
    }
}

fn bearer(parts: &Parts) -> Option<String> {
    let h = parts.headers.get(axum::http::header::AUTHORIZATION)?.to_str().ok()?;
    h.strip_prefix("Bearer ").map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

impl FromRequestParts<AppState> for Shop {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let token = bearer(parts).ok_or(AppError::Unauthorized)?;
        let session = match st.sessions.read().ok().and_then(|c| c.get(&token).cloned()) {
            Some(s) => s,
            None => {
                let s = st.auth.session(&token).await?.ok_or(AppError::Unauthorized)?;
                if let Ok(mut c) = st.sessions.write() {
                    c.insert(token.clone(), s.clone());
                }
                s
            }
        };
        let cached_name = st.shop_names.read().ok().and_then(|c| c.get(&session.shop_id).cloned());
        let name = match cached_name {
            Some(n) => n,
            None => {
                let (repos, _) = Shop::scope(st, &session.shop_id, &st.config.shop_name);
                let n = repos.profile.get().await?.map(|p| p.shop_name).unwrap_or_else(|| st.config.shop_name.clone());
                if let Ok(mut c) = st.shop_names.write() {
                    c.insert(session.shop_id.clone(), n.clone());
                }
                n
            }
        };
        let (repos, services) = Shop::scope(st, &session.shop_id, &name);
        Ok(Shop { id: session.shop_id, phone: session.phone, token, repos, services })
    }
}
