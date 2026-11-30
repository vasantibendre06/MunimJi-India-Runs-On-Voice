//! `cargo run --release --bin train_intent [-- N]` — trains the intent classifier (softmax head) on
//! N generated dev-style sentences (default 4000, different random stream from the dev eval) plus
//! the hand-written examples, and saves it as models/<model>/intent_head.json.
//! The held-out TEST set (eval_bulk/test_set.rs) is never used here.
#[allow(dead_code)]
#[path = "eval_bulk/generator.rs"]
mod generator;

use std::time::Instant;

use munimji::config::Config;
use munimji::db::seed::{catalogue, customers};
use munimji::nlp::intent::head::{SoftmaxHead, TrainConfig};
use munimji::nlp::intent::{examples, IntentModel, HEAD_FILE};
use munimji::utils::time::ist_day;
use munimji::validation::parsed::Intent;

fn main() -> anyhow::Result<()> {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(4000);
    let cfg = Config::from_env();
    let model = IntentModel::load(&cfg.model_dir)?;
    let (cust, items) = (customers(), catalogue(None));

    let mut texts: Vec<(Intent, String)> = generator::generate_with_seed(n, &ist_day(0), 1000).into_iter().map(|c| (c.intent, c.text)).collect();
    for _ in 0..3 {
        // hand-written examples count 3× (they are the curated phrasings)
        texts.extend(examples::intent_examples().iter().flat_map(|(l, xs)| xs.iter().map(|x| (*l, (*x).to_string()))));
    }
    let t = Instant::now();
    let mut x = Vec::with_capacity(texts.len());
    let mut y = Vec::with_capacity(texts.len());
    for (label, text) in &texts {
        x.push(model.features(text, &cust, &items)?);
        y.push(*label);
    }
    println!("embedded {} sentences in {:.1}s", texts.len(), t.elapsed().as_secs_f64());

    let t = Instant::now();
    let model_name = cfg.model_dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let head = SoftmaxHead::train(&x, &y, Intent::LEARNABLE.to_vec(), model_name, &TrainConfig { epochs: 400, learning_rate: 4.0, l2: 1e-4 });
    let correct = x.iter().zip(&y).filter(|(xi, yi)| head.predict(xi, None).into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|p| p.0) == Some(**yi)).count();
    println!("trained in {:.1}s · training accuracy {:.1}%", t.elapsed().as_secs_f64(), 100.0 * correct as f64 / x.len() as f64);
    let path = cfg.model_dir.join(HEAD_FILE);
    head.save(&path)?;
    println!("saved {}", path.display());
    Ok(())
}
