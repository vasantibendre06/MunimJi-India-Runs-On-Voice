//! `cargo run --bin seed`            — load demo data if the shop is empty
//! `cargo run --bin seed -- --reset` — drop the table, recreate it, load demo data
use munimji::config::Config;
use munimji::db::client::create_client;
use munimji::db::seed::{is_empty, seed_demo_data};
use munimji::db::table::{create_table, delete_table};
use munimji::repositories::Repos;
use munimji::services::Services;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = Config::from_env();
    let reset = std::env::args().any(|a| a == "--reset");
    let db = create_client(&cfg.dynamo).await;
    if reset {
        delete_table(&db, &cfg.dynamo.table).await?;
    }
    create_table(&db, &cfg.dynamo.table).await?;

    let repos = Repos::new(db, &cfg.dynamo.table, &cfg.shop_id);
    if !reset && !is_empty(&repos).await? {
        println!("Shop already has data; nothing to do. Use `--reset` to start over.");
        return Ok(());
    }
    let n = seed_demo_data(&repos).await?;
    Services::new(repos, &cfg.shop_name).stock.recompute_averages().await?;
    println!("Seeded shop \"{}\" with {n} entries.", cfg.shop_id);
    Ok(())
}
