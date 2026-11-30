//! Simulated UPI: "Simulate payment" creates a payment that waits in the inbox until the owner
//! says what it was for. A repeated txnId is a duplicate notification and is ignored.
use serde::Serialize;

use crate::domain::{Payment, PaymentStatus, Spoken};
use crate::repositories::Repos;
use crate::utils::format::{rupees, rupees_hi};
use crate::utils::ids::txn_id;
use crate::utils::time::ist_timestamp;

const DEMO_AMOUNTS: &[f64] = &[240.0, 120.0, 85.0, 350.0, 60.0, 499.0, 180.0];

#[derive(Debug, Default)]
pub struct SimulateInput {
    pub amount: Option<f64>,
    pub txn_id: Option<String>,
    pub payer_vpa: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SimulatedPayment {
    pub payment: Payment,
    pub duplicate: bool,
    pub prompt: Spoken,
}

#[derive(Clone)]
pub struct PaymentsService {
    repos: Repos,
}

impl PaymentsService {
    pub fn new(repos: Repos) -> Self {
        Self { repos }
    }

    pub async fn simulate(&self, input: SimulateInput) -> anyhow::Result<SimulatedPayment> {
        let amount = input.amount.unwrap_or_else(|| DEMO_AMOUNTS[rand::random_range(0..DEMO_AMOUNTS.len())]);
        let payment = Payment {
            txn_id: input.txn_id.unwrap_or_else(txn_id),
            amount,
            payer_vpa: Some(input.payer_vpa.unwrap_or_else(|| "customer@upi".into())),
            status: PaymentStatus::Pending,
            entry_id: None,
            created_at: ist_timestamp(),
        };
        let inserted = self.repos.payments.insert_if_new(&payment).await?;
        let stored = if inserted { payment } else { self.repos.payments.by_txn_id(&payment.txn_id).await?.unwrap_or(payment) };
        Ok(SimulatedPayment {
            prompt: Spoken::new(format!("{} aaye. Kis cheez ke liye?", rupees(stored.amount)), format!("{} आए। किस चीज़ के लिए?", rupees_hi(stored.amount)))
                .en(format!("{} received. What was it for?", rupees(stored.amount))),
            duplicate: !inserted,
            payment: stored,
        })
    }

    pub async fn pending(&self) -> anyhow::Result<Vec<Payment>> {
        self.repos.payments.pending().await
    }

    pub async fn by_txn_id(&self, id: &str) -> anyhow::Result<Option<Payment>> {
        self.repos.payments.by_txn_id(id).await
    }
}
