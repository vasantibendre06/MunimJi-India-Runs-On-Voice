use serde::{Deserialize, Serialize};

use super::records::EntryItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BillStatus {
    PaidUpi,
    PaidCash,
    /// Credit: "UDHAAR — NOT PAID".
    Udhaar,
    /// The sale was reversed; the bill stays on record, marked cancelled.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeliveryChannel {
    Print,
    Whatsapp,
    Sms,
    Pdf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillDelivery {
    pub channel: DeliveryChannel,
    pub to: Option<String>,
    /// "printed", "shared", "sent (mock)".
    pub status: String,
    pub at: String,
}

/// One bill per sale. Never edited except to mark it cancelled and to log deliveries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bill {
    /// "MJ-000042", sequential per shop.
    pub bill_no: String,
    pub entry_id: String,
    pub status: BillStatus,
    pub customer_id: Option<String>,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    /// Lines with quantity, rate and line total (rates the owner set; never invented).
    pub items: Vec<EntryItem>,
    /// Σ line totals, when every line has one.
    #[serde(default)]
    pub subtotal: Option<f64>,
    /// total − subtotal: negative = discount ("chhoot"), positive = extra.
    #[serde(default)]
    pub adjustment: Option<f64>,
    pub total: f64,
    /// Udhaar bills: what the customer owed before this bill, and after it.
    pub previous_balance: Option<f64>,
    pub total_owed: Option<f64>,
    pub created_at: String,
    pub cancelled_by: Option<String>,
    #[serde(default)]
    pub deliveries: Vec<BillDelivery>,
}

pub fn format_bill_no(n: u64) -> String {
    format!("MJ-{n:06}")
}
