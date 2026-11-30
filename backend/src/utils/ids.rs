//! Identifiers. Entry ids sort by creation time so they double as DynamoDB sort keys.
use std::sync::atomic::{AtomicU32, Ordering};

use chrono::Timelike;

use super::time::now_ist;

static SEQUENCE: AtomicU32 = AtomicU32::new(0);

fn random_hex(bytes: usize) -> String {
    (0..bytes).map(|_| format!("{:02x}", rand::random::<u8>())).collect()
}

/// "2026-11-29 18:30:05" → "20261129T183005"
pub fn entry_id_lower_bound(ist_timestamp: &str) -> String {
    ist_timestamp.replace(['-', ':'], "").replacen(' ', "T", 1)
}

/// Lower bound + millis(3) + sequence(3) + "-" + random. Millis and sequence keep entries made in the
/// same second in creation order ("undo the last entry" depends on it).
pub fn entry_id(ist_timestamp: &str) -> String {
    let millis = now_ist().nanosecond() / 1_000_000 % 1000;
    let seq = SEQUENCE.fetch_add(1, Ordering::Relaxed) % 1000;
    format!("{}{millis:03}{seq:03}-{}", entry_id_lower_bound(ist_timestamp), random_hex(3))
}

/// Login session token (256 bits).
pub fn session_token() -> String {
    random_hex(32)
}

/// A new shop's id ("s_" + 12 hex).
pub fn new_shop_id() -> String {
    format!("s_{}", random_hex(6))
}

/// 6-digit login code.
pub fn otp_code() -> String {
    format!("{:06}", rand::random_range(0..1_000_000u32))
}

pub fn reminder_id() -> String {
    format!("r_{}{}", chrono::Utc::now().timestamp_millis(), random_hex(2))
}

pub fn customer_id(name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let slug = if slug.is_empty() { "customer".to_string() } else { slug };
    format!("c_{slug}_{}", random_hex(2))
}

pub fn txn_id() -> String {
    format!("UPI{}{}", chrono::Utc::now().timestamp_millis(), random_hex(2).to_uppercase())
}
