//! Test harness: a fresh, seeded DynamoDB Local table per test. Needs DynamoDB Local on :8000.
#![allow(dead_code)]
use std::sync::atomic::{AtomicU32, Ordering};

use munimji::config::DynamoConfig;
use munimji::db::client::create_client;
use munimji::db::seed::seed_demo_data;
use munimji::db::table::{create_table, delete_table};
use munimji::domain::Source;
use munimji::repositories::Repos;
use munimji::services::Services;
use munimji::validation::commit::{CommitContext, CommitRequest};
use munimji::validation::parsed::{Intent, ParsedUtterance};

pub struct Shop {
    pub repos: Repos,
    pub services: Services,
    table: String,
}

impl Shop {
    pub async fn teardown(self) {
        let _ = delete_table(&self.repos.ctx.db, &self.table).await;
    }
}

/// A fresh table named after the test, seeded with demo data.
pub async fn setup_shop(name: &str) -> Shop {
    let table = format!("munimji_test_{name}");
    let cfg = DynamoConfig { endpoint: "http://localhost:8000".into(), region: "ap-south-1".into(), table: table.clone() };
    let db = create_client(&cfg).await;
    delete_table(&db, &table).await.expect("DynamoDB Local must be running on :8000");
    create_table(&db, &table).await.unwrap();
    let repos = Repos::new(db, &table, "test");
    seed_demo_data(&repos).await.unwrap();
    let services = Services::new(repos.clone(), "Test Store");
    services.stock.recompute_averages().await.unwrap();
    Shop { repos, services, table }
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

pub fn new_key() -> String {
    format!("test-key-{}-{}", chrono::Utc::now().timestamp_millis(), COUNTER.fetch_add(1, Ordering::Relaxed))
}

pub fn parsed(intent: Intent, f: impl FnOnce(&mut ParsedUtterance)) -> ParsedUtterance {
    let mut p = ParsedUtterance::empty(intent);
    p.confidence = 0.95;
    p.needs_confirmation = false;
    p.source = Source::OwnerEntered;
    f(&mut p);
    p
}

pub fn request(p: ParsedUtterance) -> CommitRequest {
    CommitRequest { parsed: p, idempotency_key: new_key(), context: CommitContext::default() }
}
