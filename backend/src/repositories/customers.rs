//! Customers: PK=SHOP#<shop>, SK=CUSTOMER#<id>
use aws_sdk_dynamodb::types::AttributeValue;
use aws_sdk_dynamodb::types::Put;

use super::base::{s, Item, RepoCtx, WriteOp};
use crate::db::keys;
use crate::domain::Customer;

#[derive(Clone)]
pub struct CustomersRepo(pub(super) RepoCtx);

impl CustomersRepo {
    pub fn to_item(&self, c: &Customer) -> anyhow::Result<Item> {
        self.0.to_item(keys::sk(keys::CUSTOMER, &c.id), "customer", None, c)
    }

    pub async fn all(&self) -> anyhow::Result<Vec<Customer>> {
        let mut all: Vec<Customer> = self.0.query_prefix(keys::CUSTOMER, false).await?;
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(all)
    }

    pub async fn by_id(&self, id: &str) -> anyhow::Result<Option<Customer>> {
        self.0.get(keys::sk(keys::CUSTOMER, id)).await
    }

    pub async fn by_name(&self, name: &str) -> anyhow::Result<Option<Customer>> {
        let wanted = name.to_lowercase();
        Ok(self.all().await?.into_iter().find(|c| c.name.to_lowercase() == wanted))
    }

    /// Create a customer; fails the transaction if the id already exists.
    pub fn put_op(&self, c: &Customer) -> anyhow::Result<WriteOp> {
        let put = Put::builder()
            .table_name(&self.0.table)
            .set_item(Some(self.to_item(c)?))
            .condition_expression("attribute_not_exists(PK)")
            .build()?;
        Ok(WriteOp::builder().put(put).build())
    }

    /// Self-learning: add another spoken name (no-op if already there).
    pub async fn add_alias(&self, id: &str, alias: &str) -> anyhow::Result<()> {
        self.0
            .db
            .update_item()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::CUSTOMER, id)))
            .update_expression("SET aliases = list_append(if_not_exists(aliases, :empty), :a)")
            .condition_expression("attribute_exists(PK)")
            .expression_attribute_values(":empty", AttributeValue::L(vec![]))
            .expression_attribute_values(":a", AttributeValue::L(vec![s(alias)]))
            .send()
            .await?;
        Ok(())
    }

    /// Undo a learned alias.
    pub async fn remove_alias(&self, id: &str, alias: &str) -> anyhow::Result<()> {
        let Some(mut rec) = self.by_id(id).await? else { return Ok(()) };
        rec.aliases.retain(|a| a != alias);
        self.0
            .db
            .update_item()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::CUSTOMER, id)))
            .update_expression("SET aliases = :a")
            .expression_attribute_values(":a", AttributeValue::L(rec.aliases.iter().map(|a| s(a.as_str())).collect()))
            .send()
            .await?;
        Ok(())
    }
}
