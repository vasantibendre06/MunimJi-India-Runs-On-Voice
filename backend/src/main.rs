//! MunimJi API server.
//! Startup: config → DynamoDB (create table, seed demo shop if empty) → load NLP model → serve.
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use munimji::config::Config;
use munimji::db::client::create_client;
use munimji::db::seed::{is_empty, seed_demo_data};
use munimji::db::table::create_table;
use munimji::http::{router, state::{AppState, Inner}};
use munimji::nlp::intent::IntentModel;
use munimji::nlp::pipeline::Parser;
use munimji::repositories::Repos;
use munimji::clients::sms::OtpSender;
use munimji::domain::{ShopProfile, ShopType};
use munimji::repositories::AuthRepo;
use munimji::services::auth::AuthService;
use munimji::services::Services;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=info".into())).init();
    let config = Config::from_env();

    let db = create_client(&config.dynamo).await;
    create_table(&db, &config.dynamo.table).await?;
    // The demo shop (hackathon data): seeded once, with a profile so the demo number goes straight in.
    let repos = Repos::new(db.clone(), &config.dynamo.table, &config.shop_id);
    let services = Services::new(repos.clone(), &config.shop_name);
    if is_empty(&repos).await? {
        let n = seed_demo_data(&repos).await?;
        services.stock.recompute_averages().await?;
        tracing::info!(entries = n, "seeded demo shop");
    }
    if repos.profile.get().await?.is_none() {
        repos.profile.put(&ShopProfile {
            owner_name: "Demo".into(), shop_name: config.shop_name.clone(), address: "Demo address".into(), locality: "Demo".into(),
            shop_type: ShopType::Kirana, phone: config.demo_phone.clone(), updated_at: munimji::utils::time::ist_timestamp(),
        }).await?;
    }

    let t = Instant::now();
    let model_dir = config.model_dir.clone();
    let model = tokio::task::spawn_blocking(move || IntentModel::load(&model_dir)).await??;
    tracing::info!(ms = t.elapsed().as_millis() as u64, "NLP model ready");
    let parser = Parser::new(Arc::new(model));

    // Sign-in (demo OTP: the code is shown in the app and logged here until SMS is connected).
    let auth = AuthService::new(AuthRepo::new(db.clone(), &config.dynamo.table), OtpSender::demo(), &config.demo_phone, &config.shop_id);
    // Every shop's learned sentences (each shop learns only from its own corrections).
    let mut shops = auth.all_shops().await?;
    if !shops.contains(&config.shop_id) {
        shops.push(config.shop_id.clone());
    }
    let mut learned = 0;
    for shop in &shops {
        let r = Repos::new(db.clone(), &config.dynamo.table, shop);
        learned += Services::new(r, &config.shop_name).learning.reload(&parser).await?;
    }
    tracing::info!(shops = shops.len(), sentences = learned, "self-learning: lessons reloaded");

    let xlit = munimji::clients::xlit::XlitClient::new(&config.xlit_url);
    let state = AppState(Arc::new(Inner {
        parser, config: config.clone(), db, xlit, auth, sessions: Default::default(), shop_names: Default::default(),
    }));
    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "MunimJi API listening");
    axum::serve(listener, router(state)).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await?;
    Ok(())
}
