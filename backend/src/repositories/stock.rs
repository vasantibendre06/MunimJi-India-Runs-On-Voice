//! Stock: PK=SHOP#<shop>, SK=ITEM#<item>
use aws_sdk_dynamodb::types::AttributeValue;
use aws_sdk_dynamodb::types::{Put, Update};

use super::base::{n, s, Item, RepoCtx, WriteOp};
use crate::db::keys;
use crate::domain::StockItem;

#[derive(Clone)]
pub struct StockRepo(pub(super) RepoCtx);

impl StockRepo {
    pub fn to_item(&self, it: &StockItem) -> anyhow::Result<Item> {
        self.0.to_item(keys::sk(keys::ITEM, &it.item), "item", None, it)
    }

    pub async fn all(&self) -> anyhow::Result<Vec<StockItem>> {
        self.0.query_prefix(keys::ITEM, false).await
    }

    pub async fn by_item(&self, item: &str) -> anyhow::Result<Option<StockItem>> {
        self.0.get(keys::sk(keys::ITEM, item)).await
    }

    pub fn put_op(&self, it: &StockItem) -> anyhow::Result<WriteOp> {
        let put = Put::builder().table_name(&self.0.table).set_item(Some(self.to_item(it)?)).build()?;
        Ok(WriteOp::builder().put(put).build())
    }

    /// Atomic add. The stock service clamps `delta` so quantity never goes below zero.
    pub fn add_quantity_op(&self, item: &str, delta: f64) -> anyhow::Result<WriteOp> {
        let update = self
            .update(item)
            .update_expression("ADD quantity :d")
            .condition_expression("attribute_exists(PK)")
            .expression_attribute_values(":d", n(delta))
            .build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    /// Stock move and new rate in ONE update (a transaction may touch each record only once).
    pub fn add_quantity_and_rate_op(&self, item: &str, delta: f64, rate: f64, on: &str) -> anyhow::Result<WriteOp> {
        let update = self
            .update(item)
            .update_expression("ADD quantity :d SET rate = :r, rateOn = :o")
            .condition_expression("attribute_exists(PK)")
            .expression_attribute_values(":d", n(delta))
            .expression_attribute_values(":r", n(rate))
            .expression_attribute_values(":o", s(on))
            .build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    pub fn set_quantity_op(&self, item: &str, quantity: f64) -> anyhow::Result<WriteOp> {
        let update = self.update(item).update_expression("SET quantity = :q").expression_attribute_values(":q", n(quantity)).build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    /// Set the selling rate (per stock unit) and the day it was set/confirmed.
    pub fn set_rate_op(&self, item: &str, rate: f64, on: &str) -> anyhow::Result<WriteOp> {
        let update = self
            .update(item)
            .update_expression("SET rate = :r, rateOn = :d")
            .condition_expression("attribute_exists(PK)")
            .expression_attribute_values(":r", n(rate))
            .expression_attribute_values(":d", s(on))
            .build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    /// Loose price of a packet item ("namak khula ₹20/kg"); the packet rate is untouched.
    pub fn set_loose_rate_op(&self, item: &str, rate: f64, unit: crate::domain::Unit, on: &str) -> anyhow::Result<WriteOp> {
        let update = self
            .update(item)
            .update_expression("SET looseRate = :r, looseUnit = :u, looseRateOn = :d")
            .condition_expression("attribute_exists(PK)")
            .expression_attribute_values(":r", n(rate))
            .expression_attribute_values(":u", s(unit.as_str()))
            .expression_attribute_values(":d", s(on))
            .build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    /// Mark the current rate as checked today (daily rate card: "koi badla nahi").
    pub fn confirm_rate_op(&self, item: &str, on: &str) -> anyhow::Result<WriteOp> {
        let update = self.update(item).update_expression("SET rateOn = :d").condition_expression("attribute_exists(PK)").expression_attribute_values(":d", s(on)).build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    pub async fn set_avg_daily_use(&self, item: &str, value: f64) -> anyhow::Result<()> {
        self.0
            .db
            .update_item()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::ITEM, item)))
            .update_expression("SET avgDailyUse = :v")
            .expression_attribute_values(":v", n(value))
            .send()
            .await?;
        Ok(())
    }

    /// Remove an item record (used when renaming: the item moves to a new key).
    pub fn delete_op(&self, item: &str) -> anyhow::Result<WriteOp> {
        let del = aws_sdk_dynamodb::types::Delete::builder()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::ITEM, item)))
            .build()?;
        Ok(WriteOp::builder().delete(del).build())
    }

    fn update(&self, item: &str) -> aws_sdk_dynamodb::types::builders::UpdateBuilder {
        Update::builder().table_name(&self.0.table).key("PK", s(self.0.pk())).key("SK", s(keys::sk(keys::ITEM, item)))
    }

    /// Self-learning: add another spoken name (no-op if already there).
    pub async fn add_alias(&self, item: &str, alias: &str) -> anyhow::Result<()> {
        self.0
            .db
            .update_item()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::ITEM, item)))
            .update_expression("SET aliases = list_append(if_not_exists(aliases, :empty), :a)")
            .condition_expression("attribute_exists(PK)")
            .expression_attribute_values(":empty", AttributeValue::L(vec![]))
            .expression_attribute_values(":a", AttributeValue::L(vec![s(alias)]))
            .send()
            .await?;
        Ok(())
    }

    /// Undo a learned alias.
    pub async fn remove_alias(&self, item: &str, alias: &str) -> anyhow::Result<()> {
        let Some(mut rec) = self.by_item(item).await? else { return Ok(()) };
        rec.aliases.retain(|a| a != alias);
        self.0
            .db
            .update_item()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::ITEM, item)))
            .update_expression("SET aliases = :a")
            .expression_attribute_values(":a", AttributeValue::L(rec.aliases.iter().map(|a| s(a.as_str())).collect()))
            .send()
            .await?;
        Ok(())
    }
}
