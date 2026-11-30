//! Shared DynamoDB plumbing for repositories: record (de)serialisation, paginated queries, batch writes.
use std::collections::HashMap;

use anyhow::Context;
use aws_sdk_dynamodb::types::{AttributeValue, PutRequest, WriteRequest};
use aws_sdk_dynamodb::Client;
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::db::keys;

pub type Item = HashMap<String, AttributeValue>;

/// One operation of a DynamoDB transaction (Put / Update / ConditionCheck / Delete).
pub type WriteOp = aws_sdk_dynamodb::types::TransactWriteItem;

/// Everything a repository needs: the client, the table, and which shop's partition to use.
#[derive(Clone)]
pub struct RepoCtx {
    pub db: Client,
    pub table: String,
    pub shop_id: String,
}

impl RepoCtx {
    pub fn pk(&self) -> String {
        keys::shop_pk(&self.shop_id)
    }

    /// Serialise a record and add its keys (PK, SK, entity, optional GSI1).
    pub fn to_item<T: Serialize>(&self, sk: String, entity: &str, gsi1: Option<(String, String)>, value: &T) -> anyhow::Result<Item> {
        let mut item: Item = serde_dynamo::to_item(value).context("serialise record")?;
        item.insert("PK".into(), s(self.pk()));
        item.insert("SK".into(), s(sk));
        item.insert("entity".into(), s(entity));
        if let Some((pk, sk)) = gsi1 {
            item.insert("GSI1PK".into(), s(pk));
            item.insert("GSI1SK".into(), s(sk));
        }
        Ok(item)
    }

    pub async fn get<T: DeserializeOwned>(&self, sk: String) -> anyhow::Result<Option<T>> {
        let res = self.db.get_item().table_name(&self.table).key("PK", s(self.pk())).key("SK", s(sk)).send().await?;
        res.item.map(from_item).transpose()
    }

    /// All records whose sort key starts with `prefix`, following pagination.
    pub async fn query_prefix<T: DeserializeOwned>(&self, prefix: &str, newest_first: bool) -> anyhow::Result<Vec<T>> {
        let mut out = Vec::new();
        let mut start: Option<Item> = None;
        loop {
            let res = self
                .db
                .query()
                .table_name(&self.table)
                .key_condition_expression("PK = :pk AND begins_with(SK, :p)")
                .expression_attribute_values(":pk", s(self.pk()))
                .expression_attribute_values(":p", s(prefix))
                .scan_index_forward(!newest_first)
                .set_exclusive_start_key(start.take())
                .send()
                .await?;
            for item in res.items.unwrap_or_default() {
                out.push(from_item(item)?);
            }
            match res.last_evaluated_key {
                Some(k) if !k.is_empty() => start = Some(k),
                _ => return Ok(out),
            }
        }
    }

    /// Write many items, 25 per request (DynamoDB's batch limit), retrying unprocessed ones.
    pub async fn batch_put(&self, items: Vec<Item>) -> anyhow::Result<()> {
        for chunk in items.chunks(25) {
            let mut requests: Vec<WriteRequest> = chunk
                .iter()
                .map(|it| WriteRequest::builder().put_request(PutRequest::builder().set_item(Some(it.clone())).build().expect("item set")).build())
                .collect();
            for _ in 0..5 {
                if requests.is_empty() {
                    break;
                }
                let res = self.db.batch_write_item().request_items(&self.table, requests).send().await?;
                requests = res.unprocessed_items.and_then(|mut m| m.remove(&self.table)).unwrap_or_default();
            }
        }
        Ok(())
    }

    /// Delete every record in this shop's partition except the given sort keys (demo reset).
    pub async fn clear_partition(&self, keep: &[&str]) -> anyhow::Result<usize> {
        let mut keys: Vec<Item> = Vec::new();
        let mut start: Option<Item> = None;
        loop {
            let res = self
                .db
                .query()
                .table_name(&self.table)
                .key_condition_expression("PK = :pk")
                .expression_attribute_values(":pk", s(self.pk()))
                .projection_expression("PK, SK")
                .set_exclusive_start_key(start.take())
                .send()
                .await?;
            for it in res.items.unwrap_or_default() {
                let sk = it.get("SK").and_then(|v| v.as_s().ok()).cloned().unwrap_or_default();
                if !keep.contains(&sk.as_str()) {
                    keys.push(it);
                }
            }
            match res.last_evaluated_key {
                Some(k) if !k.is_empty() => start = Some(k),
                _ => break,
            }
        }
        let n = keys.len();
        for chunk in keys.chunks(25) {
            let mut requests: Vec<WriteRequest> = chunk
                .iter()
                .map(|k| WriteRequest::builder().delete_request(aws_sdk_dynamodb::types::DeleteRequest::builder().set_key(Some(k.clone())).build().expect("key set")).build())
                .collect();
            for _ in 0..5 {
                if requests.is_empty() {
                    break;
                }
                let res = self.db.batch_write_item().request_items(&self.table, requests).send().await?;
                requests = res.unprocessed_items.and_then(|mut m| m.remove(&self.table)).unwrap_or_default();
            }
        }
        Ok(n)
    }
}

pub fn from_item<T: DeserializeOwned>(item: Item) -> anyhow::Result<T> {
    serde_dynamo::from_item(item).context("deserialise record")
}

pub fn s(v: impl Into<String>) -> AttributeValue {
    AttributeValue::S(v.into())
}

pub fn n(v: f64) -> AttributeValue {
    AttributeValue::N(v.to_string())
}

pub fn null() -> AttributeValue {
    AttributeValue::Null(true)
}
