//! Reminders: PK=SHOP#<shop>, SK=REMINDER#<id>
use aws_sdk_dynamodb::types::Put;

use super::base::{s, Item, RepoCtx, WriteOp};
use crate::db::keys;
use crate::domain::{Reminder, ReminderStatus};

#[derive(Clone)]
pub struct RemindersRepo(pub(super) RepoCtx);

impl RemindersRepo {
    pub fn to_item(&self, r: &Reminder) -> anyhow::Result<Item> {
        self.0.to_item(keys::sk(keys::REMINDER, &r.id), "reminder", None, r)
    }

    pub fn put_op(&self, r: &Reminder) -> anyhow::Result<WriteOp> {
        let put = Put::builder().table_name(&self.0.table).set_item(Some(self.to_item(r)?)).build()?;
        Ok(WriteOp::builder().put(put).build())
    }

    pub async fn all(&self) -> anyhow::Result<Vec<Reminder>> {
        self.0.query_prefix(keys::REMINDER, true).await
    }

    pub async fn by_id(&self, id: &str) -> anyhow::Result<Option<Reminder>> {
        self.0.get(keys::sk(keys::REMINDER, id)).await
    }

    pub async fn set_status(&self, id: &str, status: ReminderStatus) -> anyhow::Result<()> {
        let value = serde_json::to_value(status)?.as_str().unwrap_or("pending").to_string();
        self.0
            .db
            .update_item()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::REMINDER, id)))
            .update_expression("SET #s = :s")
            .condition_expression("attribute_exists(PK)")
            .expression_attribute_names("#s", "status")
            .expression_attribute_values(":s", s(value))
            .send()
            .await?;
        Ok(())
    }
}
