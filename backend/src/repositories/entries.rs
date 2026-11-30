//! Entries: PK=SHOP#<shop>, SK=ENTRY#<entryId>; GSI1 groups a customer's entries.
//! Idempotency guards: SK=IDEMP#<key> → entryId, written in the same transaction as the entry.
use aws_sdk_dynamodb::types::{Put, Update};
use serde::Deserialize;

use super::base::{from_item, null, s, Item, RepoCtx, WriteOp};
use crate::db::keys;
use crate::domain::Entry;
use crate::utils::ids::entry_id_lower_bound;

#[derive(Clone)]
pub struct EntriesRepo(pub(super) RepoCtx);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guard {
    entry_id: String,
}

impl EntriesRepo {
    pub fn to_item(&self, e: &Entry) -> anyhow::Result<Item> {
        let gsi1 = e
            .customer_id
            .as_ref()
            .map(|cid| (keys::customer_gsi1_pk(&self.0.shop_id, cid), keys::sk(keys::ENTRY, &e.id)));
        self.0.to_item(keys::sk(keys::ENTRY, &e.id), "entry", gsi1, e)
    }

    pub fn guard_item(&self, key: &str, entry_id: &str) -> Item {
        Item::from([
            ("PK".into(), s(self.0.pk())),
            ("SK".into(), s(keys::sk(keys::IDEMPOTENCY, key))),
            ("entity".into(), s("idempotency")),
            ("key".into(), s(key)),
            ("entryId".into(), s(entry_id)),
        ])
    }

    pub fn put_op(&self, e: &Entry) -> anyhow::Result<WriteOp> {
        let put = Put::builder()
            .table_name(&self.0.table)
            .set_item(Some(self.to_item(e)?))
            .condition_expression("attribute_not_exists(PK)")
            .build()?;
        Ok(WriteOp::builder().put(put).build())
    }

    /// Fails the whole transaction if `key` was used before: that is how duplicates are ignored.
    pub fn idempotency_op(&self, key: &str, entry_id: &str) -> anyhow::Result<WriteOp> {
        let put = Put::builder()
            .table_name(&self.0.table)
            .set_item(Some(self.guard_item(key, entry_id)))
            .condition_expression("attribute_not_exists(PK)")
            .build()?;
        Ok(WriteOp::builder().put(put).build())
    }

    /// Mark an entry reversed; fails if it was already reversed.
    pub fn mark_reversed_op(&self, id: &str, reversal_id: &str) -> anyhow::Result<WriteOp> {
        let update = Update::builder()
            .table_name(&self.0.table)
            .key("PK", s(self.0.pk()))
            .key("SK", s(keys::sk(keys::ENTRY, id)))
            .update_expression("SET reversedBy = :r")
            .condition_expression("attribute_exists(PK) AND (attribute_not_exists(reversedBy) OR reversedBy = :null)")
            .expression_attribute_values(":r", s(reversal_id))
            .expression_attribute_values(":null", null())
            .build()?;
        Ok(WriteOp::builder().update(update).build())
    }

    pub async fn by_id(&self, id: &str) -> anyhow::Result<Option<Entry>> {
        self.0.get(keys::sk(keys::ENTRY, id)).await
    }

    pub async fn entry_id_for_key(&self, key: &str) -> anyhow::Result<Option<String>> {
        let guard: Option<Guard> = self.0.get(keys::sk(keys::IDEMPOTENCY, key)).await?;
        Ok(guard.map(|g| g.entry_id))
    }

    /// Entries with createdAt in [from, to), oldest first. Ids sort by time → one key-range query.
    pub async fn between(&self, from: &str, to: &str) -> anyhow::Result<Vec<Entry>> {
        let lo = keys::sk(keys::ENTRY, &entry_id_lower_bound(from));
        let hi = keys::sk(keys::ENTRY, &entry_id_lower_bound(to));
        self.query(|q| {
            q.key_condition_expression("PK = :pk AND SK BETWEEN :a AND :b")
                .expression_attribute_values(":pk", s(self.0.pk()))
                .expression_attribute_values(":a", s(&lo))
                .expression_attribute_values(":b", s(&hi))
        })
        .await
    }

    pub async fn for_customer(&self, customer_id: &str) -> anyhow::Result<Vec<Entry>> {
        let gpk = keys::customer_gsi1_pk(&self.0.shop_id, customer_id);
        self.query(|q| q.index_name(keys::GSI1).key_condition_expression("GSI1PK = :g").expression_attribute_values(":g", s(&gpk)))
            .await
    }

    /// Most recent entry that still counts (for "pichli entry galat hai").
    pub async fn latest_active(&self) -> anyhow::Result<Option<Entry>> {
        let mut start: Option<Item> = None;
        loop {
            let res = self
                .0
                .db
                .query()
                .table_name(&self.0.table)
                .key_condition_expression("PK = :pk AND begins_with(SK, :p)")
                .expression_attribute_values(":pk", s(self.0.pk()))
                .expression_attribute_values(":p", s(keys::ENTRY))
                .scan_index_forward(false)
                .limit(25)
                .set_exclusive_start_key(start.take())
                .send()
                .await?;
            for item in res.items.unwrap_or_default() {
                let e: Entry = from_item(item)?;
                if e.is_active() {
                    return Ok(Some(e));
                }
            }
            match res.last_evaluated_key {
                Some(k) if !k.is_empty() => start = Some(k),
                _ => return Ok(None),
            }
        }
    }

    async fn query(
        &self,
        build: impl Fn(aws_sdk_dynamodb::operation::query::builders::QueryFluentBuilder) -> aws_sdk_dynamodb::operation::query::builders::QueryFluentBuilder,
    ) -> anyhow::Result<Vec<Entry>> {
        let mut out = Vec::new();
        let mut start: Option<Item> = None;
        loop {
            let res = build(self.0.db.query().table_name(&self.0.table)).set_exclusive_start_key(start.take()).send().await?;
            for item in res.items.unwrap_or_default() {
                out.push(from_item(item)?);
            }
            match res.last_evaluated_key {
                Some(k) if !k.is_empty() => start = Some(k),
                _ => return Ok(out),
            }
        }
    }
}
