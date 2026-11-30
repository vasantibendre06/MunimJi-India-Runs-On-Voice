//! The only code that talks to DynamoDB. Reads are async methods; writes are returned as
//! `WriteOp`s and committed together with `Repos::commit` (one atomic transaction).
mod auth;
mod base;
mod bills;
mod customers;
mod entries;
mod lessons;
mod payments;
mod profile;
mod rates;
mod reminders;
mod stock;
mod transaction;

pub use auth::AuthRepo;
pub use base::{Item, RepoCtx, WriteOp};
pub use profile::ProfileRepo;
pub use bills::BillsRepo;
pub use customers::CustomersRepo;
pub use entries::EntriesRepo;
pub use lessons::LessonsRepo;
pub use payments::PaymentsRepo;
pub use rates::RatesRepo;
pub use reminders::RemindersRepo;
pub use stock::StockRepo;
pub use transaction::TxError;

use aws_sdk_dynamodb::Client;

#[derive(Clone)]
pub struct Repos {
    pub ctx: RepoCtx,
    pub bills: BillsRepo,
    pub customers: CustomersRepo,
    pub entries: EntriesRepo,
    pub stock: StockRepo,
    pub reminders: RemindersRepo,
    pub payments: PaymentsRepo,
    pub rates: RatesRepo,
    pub lessons: LessonsRepo,
    pub profile: ProfileRepo,
}

impl Repos {
    pub fn new(db: Client, table: impl Into<String>, shop_id: impl Into<String>) -> Self {
        let ctx = RepoCtx { db, table: table.into(), shop_id: shop_id.into() };
        Self {
            bills: BillsRepo(ctx.clone()),
            customers: CustomersRepo(ctx.clone()),
            entries: EntriesRepo(ctx.clone()),
            stock: StockRepo(ctx.clone()),
            reminders: RemindersRepo(ctx.clone()),
            payments: PaymentsRepo(ctx.clone()),
            rates: RatesRepo(ctx.clone()),
            lessons: LessonsRepo(ctx.clone()),
            profile: ProfileRepo(ctx.clone()),
            ctx,
        }
    }

    pub async fn commit(&self, ops: Vec<WriteOp>) -> Result<(), TxError> {
        transaction::commit(&self.ctx, ops).await
    }
}
