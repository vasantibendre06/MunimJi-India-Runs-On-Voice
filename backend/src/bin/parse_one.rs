//! `cargo run --release --bin parse_one -- "do kilo chawal aur tel, Sharma ji ka" [--pending 240]`
//! Prints exactly what MunimJi understood (draft JSON), using the demo shop's customers and items.
use std::sync::Arc;

use munimji::config::Config;
use munimji::db::seed::SEED_CUSTOMERS;
use munimji::domain::{Customer, StockItem};
use munimji::nlp::intent::IntentModel;
use munimji::nlp::pipeline::Parser;
use munimji::nlp::types::{ParseContext, PendingPayment};
use munimji::utils::time::ist_day;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pending = args.iter().position(|a| a == "--pending").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f64>().ok());
    let texts: Vec<&String> = args.iter().enumerate().filter(|(i, a)| !a.starts_with("--") && (*i == 0 || args[*i - 1] != "--pending")).map(|(_, a)| a).collect();

    let customers: Vec<Customer> = SEED_CUSTOMERS
        .iter()
        .map(|(id, n, hi, _)| Customer { id: (*id).into(), name: (*n).into(), name_hi: Some((*hi).into()), phone: None, created_at: String::new(), aliases: vec![] })
        .collect();
    let items: Vec<StockItem> = munimji::db::seed::catalogue(None);
    let parser = Parser::new(Arc::new(IntentModel::load(&Config::from_env().model_dir)?));
    for text in texts {
        let ctx = ParseContext { shop_id: "test",
            today: ist_day(0),
            customers: &customers,
            items: &items,
            pending_payment: pending.map(|a| PendingPayment { txn_id: "debug".into(), amount: a }),
            stt_confidence: None,
        };
        let d = parser.parse(text, &ctx)?;
        println!("\n>> {text}");
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({
            "parsed": d.parsed, "readback": d.readback, "question": d.question, "choices": d.choices,
            "modelInput": d.prediction.as_ref().map(|p| &p.model_input),
            "modelScore": d.prediction.as_ref().map(|p| (p.score, p.agreement)),
        }))?);
    }
    Ok(())
}
