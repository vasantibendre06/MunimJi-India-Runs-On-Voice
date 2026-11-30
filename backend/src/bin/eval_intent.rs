//! `cargo run --release --bin eval_intent` — intent accuracy on held-out sentences, plus speed and RAM.
//! Re-run after editing `nlp/intent/examples.rs` or changing the model.
use std::time::Instant;

use munimji::config::Config;
use munimji::db::seed::SEED_CUSTOMERS;
use munimji::domain::{Customer, StockItem};
use munimji::nlp::intent::IntentModel;
use munimji::validation::parsed::Intent;

/// Sentences NOT in the examples, phrased differently on purpose.
const HELD_OUT: &[(&str, Intent)] = &[
    ("teen kilo aata aur ek tel verma ji ka upi", Intent::LogSale),
    ("चार पैकेट बिस्कुट कैश में दिए", Intent::LogSale),
    ("ek kilo cheeni 45 rupaye", Intent::LogSale),
    ("दो लीटर दूध 120 का", Intent::LogSale),
    ("dukaan ki safai ka kharcha 100", Intent::LogExpense),
    ("गैस सिलेंडर का खर्चा 900", Intent::LogExpense),
    ("mishra ji ko 600 ka saaman udhaar pe", Intent::LogUdhaar),
    ("सिंह साहब के खाते में 250 लिखो", Intent::LogUdhaar),
    ("verma ji ne 150 wapas kiye", Intent::SettleUdhaar),
    ("गुप्ता जी ने 400 नकद चुकाए", Intent::SettleUdhaar),
    ("30 kilo aata aaya 1100 ka", Intent::LogRestock),
    ("सप्लायर से 5 पेटी साबुन आई 1500 की", Intent::LogRestock),
    ("daal ka stock 12 kilo hai", Intent::SetStock),
    ("मैगी का स्टॉक 50 पैकेट है", Intent::SetStock),
    ("rekha didi ka udhaar ravivaar ko yaad dilana", Intent::SetReminder),
    ("दूध कम हो जाए तो बताना", Intent::SetReminder),
    ("is hafte kitna udhaar diya", Intent::Query),
    ("आज कितना कैश आया", Intent::Query),
    ("sabse kam kya bika is mahine", Intent::Query),
    ("woh wali entry galat thi cancel", Intent::CorrectLast),
    ("पिछला वाला गलत है हटाओ", Intent::CorrectLast),
];

fn rss_mb() -> u64 {
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output();
    out.ok().and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|s| s.trim().parse::<u64>().ok()).map(|kb| kb / 1024).unwrap_or(0)
}

fn main() -> anyhow::Result<()> {
    let cfg = Config::from_env();
    println!("baseline RSS {} MB", rss_mb());
    let t0 = Instant::now();
    let _tok = tokenizers::Tokenizer::from_file(cfg.model_dir.join("tokenizer.json")).map_err(|e| anyhow::anyhow!("{e}"))?;
    println!("after tokenizer alone RSS {} MB", rss_mb());
    drop(_tok);
    let model = IntentModel::load(&cfg.model_dir)?;
    println!("model + examples ready in {} ms, RSS {} MB", t0.elapsed().as_millis(), rss_mb());

    let customers: Vec<Customer> = SEED_CUSTOMERS
        .iter()
        .map(|(id, n, hi, _)| Customer { id: (*id).into(), name: (*n).into(), name_hi: Some((*hi).into()), phone: None, created_at: String::new(), aliases: vec![] })
        .collect();
    // The demo shop's catalogue, as a live request would have.
    let items: Vec<StockItem> = munimji::db::seed::catalogue(None);

    let mut correct = 0;
    let t1 = Instant::now();
    for (text, expected) in HELD_OUT {
        let r = model.classify(text, &customers, &items)?;
        let ok = r.intent == *expected;
        correct += usize::from(ok);
        println!("{} {:<14} → {:<14} score={:.3} agree={:.2}  {text}", if ok { '✓' } else { '✗' }, format!("{expected:?}"), format!("{:?}", r.intent), r.score, r.agreement);
    }
    let per = t1.elapsed().as_secs_f64() * 1000.0 / HELD_OUT.len() as f64;
    println!("\naccuracy {correct}/{} = {:.0}%  · {per:.1} ms/utterance · RSS {} MB", HELD_OUT.len(), 100.0 * correct as f64 / HELD_OUT.len() as f64, rss_mb());
    Ok(())
}
