//! Bills: PK=SHOP#<shop>, SK=BILL#<billNo>; bill numbers from an atomic counter (SK=COUNTER#bill).
use aws_sdk_dynamodb::types::{Put, ReturnValue, Update};

use super::base::{n, s, Item, RepoCtx, WriteOp};
use crate::db::keys;
use crate::domain::{format_bill_no, Bill, BillDelivery};

#[derive(Clone)]
pub struct BillsRepo(pub(super) RepoCtx);

impl BillsRepo {
    pub fn to_item(&self, b: &Bill) -> anyhow::Result<Item> {
        self.0.to_item(keys::sk(keys::BILL, &b.bill_no), "bill", None, b)
    }

    /// Reserve the next bill number. Atomic; a number reserved for a write that then fails is
    /// skipped (a gap), never reused — the usual trade-off for sequential numbers.
    pub async fn next_number(&self) -> anyhow::Result<String> {
        let res = self
            .0
            .db
            .update_item()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::COUNTER, "bill")))
            .update_expression("ADD #v :one")
            .expression_attribute_names("#v", "value")
            .expression_attribute_values(":one", n(1.0))
            .return_values(ReturnValue::UpdatedNew)
            .send()
            .await?;
        let value = res
            .attributes
            .and_then(|a| a.get("value").and_then(|v| v.as_n().ok()).and_then(|v| v.parse::<u64>().ok()))
            .ok_or_else(|| anyhow::anyhow!("bill counter returned no value"))?;
        Ok(format_bill_no(value))
    }

    pub fn put_op(&self, b: &Bill) -> anyhow::Result<WriteOp> {
        let put = Put::builder()
            .table_name(&self.0.table)
            .set_item(Some(self.to_item(b)?))
            .condition_expression("attribute_not_exists(PK)")
            .build()?;
        Ok(WriteOp::builder().put(put).build())
    }

    /// Mark cancelled (sale reversed). Fails if already cancelled.
    pub fn cancel_op(&self, bill_no: &str, reversal_id: &str) -> anyhow::Result<WriteOp> {
        let update = Update::builder()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::BILL, bill_no)))
            .update_expression("SET #s = :c, cancelledBy = :r")
            .condition_expression("attribute_exists(PK) AND #s <> :c")
            .expression_attribute_names("#s", "status")
            .expression_attribute_values(":c", s("cancelled"))
            .expression_attribute_values(":r", s(reversal_id))
            .build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    pub async fn by_no(&self, bill_no: &str) -> anyhow::Result<Option<Bill>> {
        self.0.get(keys::sk(keys::BILL, bill_no)).await
    }

    /// Newest first.
    pub async fn all(&self) -> anyhow::Result<Vec<Bill>> {
        self.0.query_prefix(keys::BILL, true).await
    }

    /// Append to the delivery log (print / WhatsApp / SMS / PDF).
    pub async fn add_delivery(&self, bill_no: &str, d: &BillDelivery) -> anyhow::Result<()> {
        let value: aws_sdk_dynamodb::types::AttributeValue = serde_dynamo::to_attribute_value(vec![d.clone()])?;
        self.0
            .db
            .update_item()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::BILL, bill_no)))
            .update_expression("SET deliveries = list_append(if_not_exists(deliveries, :empty), :d)")
            .condition_expression("attribute_exists(PK)")
            .expression_attribute_values(":d", value)
            .expression_attribute_values(":empty", aws_sdk_dynamodb::types::AttributeValue::L(vec![]))
            .send()
            .await?;
        Ok(())
    }
}
