//! `cargo run --bin create_table` — create the DynamoDB table (no-op if it exists).
use munimji::config::Config;
use munimji::db::{client::create_client, table::create_table};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = Config::from_env();
    let db = create_client(&cfg.dynamo).await;
    create_table(&db, &cfg.dynamo.table).await?;
    let at = if cfg.dynamo.endpoint.is_empty() { "AWS" } else { cfg.dynamo.endpoint.as_str() };
    println!("Table \"{}\" ready at {at}.", cfg.dynamo.table);
    Ok(())
}
