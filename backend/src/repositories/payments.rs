//! Simulated UPI inbox: PK=SHOP#<shop>, SK=PAYMENT#<txnId>
use aws_sdk_dynamodb::types::Update;

use super::base::{null, s, RepoCtx, WriteOp};
use crate::db::keys;
use crate::domain::{Payment, PaymentStatus};

#[derive(Clone)]
pub struct PaymentsRepo(pub(super) RepoCtx);

impl PaymentsRepo {
    /// `false` if this txnId was already received (a duplicate notification).
    pub async fn insert_if_new(&self, p: &Payment) -> anyhow::Result<bool> {
        let item = self.0.to_item(keys::sk(keys::PAYMENT, &p.txn_id), "payment", None, p)?;
        let res = self
            .0
            .db
            .put_item()
            .table_name(&self.0.table)
            .set_item(Some(item))
            .condition_expression("attribute_not_exists(PK)")
            .send()
            .await;
        match res {
            Ok(_) => Ok(true),
            Err(err) if err.as_service_error().is_some_and(|e| e.is_conditional_check_failed_exception()) => Ok(false),
            Err(err) => Err(err.into()),
        }
    }

    pub async fn by_txn_id(&self, txn_id: &str) -> anyhow::Result<Option<Payment>> {
        self.0.get(keys::sk(keys::PAYMENT, txn_id)).await
    }

    pub async fn pending(&self) -> anyhow::Result<Vec<Payment>> {
        let all: Vec<Payment> = self.0.query_prefix(keys::PAYMENT, true).await?;
        Ok(all.into_iter().filter(|p| p.status == PaymentStatus::Pending).collect())
    }

    /// Tag a payment to its sale; fails if it was already tagged.
    pub fn mark_tagged_op(&self, txn_id: &str, entry_id: &str) -> anyhow::Result<WriteOp> {
        let update = self
            .update(txn_id)
            .update_expression("SET #s = :tagged, entryId = :e")
            .condition_expression("#s = :pending")
            .expression_attribute_names("#s", "status")
            .expression_attribute_values(":tagged", s("tagged"))
            .expression_attribute_values(":pending", s("pending"))
            .expression_attribute_values(":e", s(entry_id))
            .build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    /// When a tagged sale is reversed, its payment goes back to the inbox.
    pub fn untag_op(&self, txn_id: &str) -> anyhow::Result<WriteOp> {
        let update = self
            .update(txn_id)
            .update_expression("SET #s = :pending, entryId = :null")
            .expression_attribute_names("#s", "status")
            .expression_attribute_values(":pending", s("pending"))
            .expression_attribute_values(":null", null())
            .build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    fn update(&self, txn_id: &str) -> aws_sdk_dynamodb::types::builders::UpdateBuilder {
        Update::builder().table_name(&self.0.table).key("PK", s(self.0.pk())).key("SK", s(keys::sk(keys::PAYMENT, txn_id)))
    }
}
