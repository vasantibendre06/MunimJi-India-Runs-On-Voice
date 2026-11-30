//! Commits write operations as one DynamoDB transaction (all or nothing).
use aws_sdk_dynamodb::operation::transact_write_items::TransactWriteItemsError;

use super::base::{RepoCtx, WriteOp};

const MAX_OPS: usize = 100;

#[derive(Debug, thiserror::Error)]
pub enum TxError {
    /// Indexes (in submission order) of operations whose condition failed.
    #[error("transaction condition failed at {0:?}")]
    ConditionFailed(Vec<usize>),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub async fn commit(ctx: &RepoCtx, ops: Vec<WriteOp>) -> Result<(), TxError> {
    if ops.is_empty() {
        return Ok(());
    }
    if ops.len() > MAX_OPS {
        return Err(TxError::Other(anyhow::anyhow!("too many operations in one transaction: {}", ops.len())));
    }
    match ctx.db.transact_write_items().set_transact_items(Some(ops)).send().await {
        Ok(_) => Ok(()),
        Err(err) => {
            if let Some(TransactWriteItemsError::TransactionCanceledException(e)) = err.as_service_error() {
                let failed: Vec<usize> = e
                    .cancellation_reasons()
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.code() == Some("ConditionalCheckFailed"))
                    .map(|(i, _)| i)
                    .collect();
                if !failed.is_empty() {
                    return Err(TxError::ConditionFailed(failed));
                }
            }
            Err(TxError::Other(anyhow::Error::new(err).context("transact write")))
        }
    }
}
