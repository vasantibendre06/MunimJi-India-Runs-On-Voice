//! Bills: lookup, formats, and the delivery log. Bills are created by `ledger` with the sale,
//! in the same transaction. WhatsApp and SMS sends are mocked ("sent (mock)") for the prototype.
use serde::Serialize;

use super::bill_render;
use crate::domain::{Bill, BillDelivery, DeliveryChannel};
use crate::repositories::Repos;
use crate::utils::time::ist_timestamp;

#[derive(Debug, Serialize)]
pub struct DeliveryResult {
    pub delivery: BillDelivery,
    /// What was (or would be) sent: SMS text, WhatsApp text, or nothing for print/PDF.
    pub message: Option<String>,
}

#[derive(Clone)]
pub struct BillsService {
    repos: Repos,
    shop_name: String,
}

impl BillsService {
    pub fn new(repos: Repos, shop_name: String) -> Self {
        Self { repos, shop_name }
    }

    pub async fn get(&self, bill_no: &str) -> anyhow::Result<Option<Bill>> {
        self.repos.bills.by_no(bill_no).await
    }

    pub async fn list(&self, limit: usize) -> anyhow::Result<Vec<Bill>> {
        let mut all = self.repos.bills.all().await?;
        all.truncate(limit);
        Ok(all)
    }

    pub fn receipt_text(&self, b: &Bill) -> String {
        bill_render::receipt_text(b, &self.shop_name)
    }

    pub fn html(&self, b: &Bill) -> String {
        bill_render::html(b, &self.shop_name)
    }

    pub fn sms_text(&self, b: &Bill) -> String {
        bill_render::sms_text(b, &self.shop_name)
    }

    /// Record a delivery. Print/PDF happen on the phone; the app reports them here.
    pub async fn deliver(&self, b: &Bill, channel: DeliveryChannel, to: Option<String>) -> anyhow::Result<DeliveryResult> {
        let to = to.or_else(|| b.customer_phone.clone());
        let (status, message) = match channel {
            DeliveryChannel::Whatsapp => ("sent (mock)", Some(self.receipt_text(b))),
            DeliveryChannel::Sms => ("sent (mock)", Some(self.sms_text(b))),
            DeliveryChannel::Print => ("printed", None),
            DeliveryChannel::Pdf => ("shared", None),
        };
        let delivery = BillDelivery { channel, to, status: status.into(), at: ist_timestamp() };
        self.repos.bills.add_delivery(&b.bill_no, &delivery).await?;
        Ok(DeliveryResult { delivery, message })
    }
}
