//! Sign-in and shop profile records. One mobile number = one shop.
use serde::{Deserialize, Serialize};

/// A registered mobile number and the shop it owns.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub phone: String,
    pub shop_id: String,
    pub created_at: String,
}

/// The latest OTP sent to a number (only a hash of the code is stored).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpChallenge {
    pub phone: String,
    pub code_hash: String,
    pub salt: String,
    /// Unix seconds.
    pub sent_at: i64,
    pub expires_at: i64,
    pub attempts: u32,
}

/// A signed-in device.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub token: String,
    pub phone: String,
    pub shop_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopType {
    Kirana,
    FancyGifts,
    Books,
    Stationery,
    Pharmacy,
    Dairy,
    Bakery,
    FruitsVegetables,
    Hardware,
    Other,
}

/// Filled once after the first sign-in; editable later.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopProfile {
    pub owner_name: String,
    pub shop_name: String,
    pub address: String,
    pub locality: String,
    pub shop_type: ShopType,
    pub phone: String,
    pub updated_at: String,
}
