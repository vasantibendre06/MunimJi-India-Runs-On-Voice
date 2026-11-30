//! Rate history: PK=SHOP#<shop>, SK=RATE#<item>#<at>. Every rate change is kept.
use aws_sdk_dynamodb::types::Put;

use super::base::{RepoCtx, WriteOp};
use crate::db::keys;
use crate::domain::RateChange;

#[derive(Clone)]
pub struct RatesRepo(pub(super) RepoCtx);

impl RatesRepo {
    pub fn put_op(&self, r: &RateChange) -> anyhow::Result<WriteOp> {
        let sk = keys::sk(keys::RATE, &format!("{}#{}", r.item, r.at));
        let put = Put::builder().table_name(&self.0.table).set_item(Some(self.0.to_item(sk, "rate", None, r)?)).build()?;
        Ok(WriteOp::builder().put(put).build())
    }

    /// One item's changes, oldest first.
    pub async fn history(&self, item: &str) -> anyhow::Result<Vec<RateChange>> {
        self.0.query_prefix(&keys::sk(keys::RATE, &format!("{item}#")), false).await
    }

    /// All changes, newest first.
    pub async fn all(&self) -> anyhow::Result<Vec<RateChange>> {
        self.0.query_prefix(keys::RATE, true).await
    }
}
