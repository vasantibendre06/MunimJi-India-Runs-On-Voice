//! The shop's profile: owner, shop name, address, locality, shop type.
use serde::Deserialize;

use crate::domain::{ShopProfile, ShopType, Spoken};
use crate::error::{AppError, AppResult};
use crate::repositories::Repos;
use crate::utils::time::ist_timestamp;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub owner_name: String,
    pub shop_name: String,
    pub address: String,
    pub locality: String,
    pub shop_type: ShopType,
}

#[derive(Clone)]
pub struct ProfileService {
    repos: Repos,
}

impl ProfileService {
    pub fn new(repos: Repos) -> Self {
        Self { repos }
    }

    pub async fn get(&self) -> anyhow::Result<Option<ShopProfile>> {
        self.repos.profile.get().await
    }

    pub async fn save(&self, phone: &str, input: ProfileInput) -> AppResult<ShopProfile> {
        let clean = |s: &str| s.trim().to_string();
        let (owner_name, shop_name, address, locality) = (clean(&input.owner_name), clean(&input.shop_name), clean(&input.address), clean(&input.locality));
        if owner_name.is_empty() || shop_name.is_empty() || address.is_empty() || locality.is_empty() {
            let show = "Naam, dukaan ka naam, pata aur ilaaka — sab bhariye.";
            return Err(AppError::bad_request("profile_incomplete", show, Some(Spoken::new(show, "नाम, दुकान का नाम, पता और इलाका — सब भरिए।").en("Please fill in your name, shop name, address and locality."))));
        }
        let p = ShopProfile { owner_name, shop_name, address, locality, shop_type: input.shop_type, phone: phone.to_string(), updated_at: ist_timestamp() };
        self.repos.profile.put(&p).await?;
        Ok(p)
    }
}
