//! `cargo run --release --bin eval_bulk -- <dev|test> [N]`
//! Runs N (default 1200) generated, labelled sentences through the real parser and scores intent +
//! every slot. `dev` = tuning set (demo shop); `test` = held-out set (different shop & templates,
//! never tuned on) — the only numbers to report. Writes target/eval_<set>_failures.tsv and
//! target/eval_<set>_report.json.
mod generator;
mod test_mixed;
mod test_set;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

use generator::{generate, Case, ExpCustomer};
use munimji::config::Config;
use munimji::db::seed::SEED_CUSTOMERS;
use munimji::domain::{Customer, StockItem, Unit};
use munimji::nlp::intent::IntentModel;
use munimji::nlp::pipeline::Parser;
use munimji::nlp::types::{Draft, ParseContext, PendingPayment};
use munimji::utils::time::ist_day;
use munimji::validation::parsed::Intent;

fn shop() -> (Vec<Customer>, Vec<StockItem>) {
    let customers = SEED_CUSTOMERS
        .iter()
        .map(|(id, n, hi, _)| Customer { id: (*id).into(), name: (*n).into(), name_hi: Some((*hi).into()), phone: None, created_at: String::new(), aliases: vec![] })
        .collect();
    let items = munimji::db::seed::catalogue(None);
    (customers, items)
}

/// Owner's rule: the bill is always Σ qty × rate when every line has both (no question).
/// So for such sales the expected amount is the rate total, computed from the shop's rates.
fn expected_amount(c: &Case, items: &[StockItem]) -> Option<f64> {
    if c.pending_amount.is_some() || !matches!(c.intent, Intent::LogSale | Intent::LogUdhaar) {
        return c.amount;
    }
    let Some(lines) = &c.items else { return c.amount };
    if lines.len() == 1 {
        return c.amount; // one item: the price said is that line's price (rate = price ÷ qty)
    }
    let mut total = 0.0;
    for l in lines {
        let Some(stock) = items.iter().find(|s| s.item == l.name) else { return c.amount };
        let (Some(q), Some(r)) = (l.quantity, stock.rate) else { return c.amount };
        let Some(q) = munimji::utils::units::to_stock_unit(Some(q), l.unit, stock.unit) else { return c.amount };
        total += q * r;
    }
    if lines.is_empty() { c.amount } else { Some((total * 100.0).round() / 100.0) }
}

/// Field-by-field comparison. Returns the names of fields that were wrong.
fn check(c: &Case, d: &Draft, items: &[StockItem]) -> Vec<String> {
    let p = &d.parsed;
    let mut wrong = Vec::new();
    let expected = expected_amount(c, items);
    let c = &Case { amount: expected, ..c.clone() };
    let close = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(x), Some(y)) => (x - y).abs() < 1e-6,
        (None, None) => true,
        _ => false,
    };
    if c.amount.is_some() && !close(c.amount, p.amount) {
        wrong.push(format!("amount {:?}≠{:?}", p.amount, c.amount));
    }
    if c.method.is_some() && c.method != p.payment_method {
        wrong.push(format!("method {:?}≠{:?}", p.payment_method, c.method));
    }
    if let Some(exp) = &c.rates {
        let mut got: Vec<(String, f64)> = p.items.iter().filter_map(|i| i.rate.map(|r| (i.name.clone(), r))).collect();
        let mut want = exp.clone();
        got.sort_by(|a, b| a.0.cmp(&b.0));
        want.sort_by(|a, b| a.0.cmp(&b.0));
        if got != want {
            wrong.push(format!("rates {got:?}≠{want:?}"));
        }
    }
    if let Some(exp) = &c.items {
        let got: Vec<_> = p.items.iter().map(|i| (i.name.clone(), i.quantity, i.unit)).collect();
        let want: Vec<_> = exp.iter().map(|i| (i.name.clone(), i.quantity, i.unit)).collect();
        let same_name = |g: &str, w: &str| {
            g == w || (!items.iter().any(|s| s.item == w) && {
                use munimji::nlp::resolver::phonetic::{english_sound_key, key_similarity, phonetic_key};
                let kg = phonetic_key(&g.replace(' ', ""));
                let by_spelling = phonetic_key(&w.replace(' ', ""));
                let by_sound: String = w.split(' ').map(english_sound_key).collect();
                key_similarity(&kg, &by_spelling) >= 0.7 || key_similarity(&kg, &by_sound) >= 0.7
            })
        };
        // Owner's rule: a liquid said in kilos is litres ("aadha kilo doodh" = 0.5 litre).
        let liquid = |name: &str| items.iter().any(|s| s.item == name && s.unit.measure() == munimji::domain::Measure::Volume);
        let same_unit = |g: Option<Unit>, w: Option<Unit>, name: &str| {
            g == w || g.is_none() || (liquid(name) && matches!((w, g), (Some(Unit::Kg), Some(Unit::L)) | (Some(Unit::G), Some(Unit::Ml))))
        };
        let ok = got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| same_name(&g.0, &w.0) && g.1 == w.1 && same_unit(g.2, w.2, &w.0));
        if !ok {
            wrong.push(format!("items {got:?}≠{want:?}"));
        }
    }
    match &c.customer {
        Some(ExpCustomer::Known(id)) if p.customer.as_ref().and_then(|x| x.id.as_ref()) != Some(id) => {
            wrong.push(format!("customer {:?}≠{id}", p.customer.as_ref().map(|x| (&x.id, &x.name_spoken))));
        }
        Some(ExpCustomer::New) if !p.customer.as_ref().is_some_and(|x| x.id.is_none() && x.name_spoken.is_some()) => {
            wrong.push(format!("customer {:?}≠new", p.customer.as_ref().map(|x| (&x.id, &x.name_spoken))));
        }
        _ => {}
    }
    if c.date.is_some() && p.reminder.as_ref().and_then(|r| r.remind_on.clone()) != c.date {
        wrong.push(format!("date {:?}≠{:?}", p.reminder.as_ref().and_then(|r| r.remind_on.clone()), c.date));
    }
    if c.reminder_item.is_some() && p.reminder.as_ref().and_then(|r| r.item.clone()) != c.reminder_item {
        wrong.push(format!("watch {:?}≠{:?}", p.reminder.as_ref().and_then(|r| r.item.clone()), c.reminder_item));
    }
    if let Some(m) = c.metric
        && p.query.as_ref().map(|q| q.metric) != Some(m)
    {
        wrong.push(format!("metric {:?}≠{m:?}", p.query.as_ref().map(|q| q.metric)));
    }
    if let Some(per) = c.period
        && p.query.as_ref().map(|q| q.period) != Some(per)
    {
        wrong.push(format!("period {:?}≠{per:?}", p.query.as_ref().map(|q| q.period)));
    }
    wrong
}

#[derive(Default)]
struct Row {
    n: usize,
    intent_ok: usize,
    all_ok: usize,
    asked: usize,
    /// Wrong somewhere AND not flagged for confirmation: the dangerous case.
    silent_wrong: usize,
    conf_sum: f64,
}

fn main() -> anyhow::Result<()> {
    let set = std::env::args().nth(1).unwrap_or_else(|| "dev".into());
    let n: usize = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(1200);
    let cfg = Config::from_env();
    let today = ist_day(0);
    let (cases, (customers, items)) = match set.as_str() {
        "test" => (test_set::generate(n, &today), test_set::shop()),
        "mixed" => (test_mixed::generate(n, &today), shop()),
        _ => (generate(n, &today), shop()),
    };
    let model = Arc::new(IntentModel::load(&cfg.model_dir)?);
    let parser = Parser::new(model);
    // New item names go through IndicXlit like the live app (if the xlit service is running).
    let rt = tokio::runtime::Runtime::new()?;
    let xlit = munimji::clients::xlit::XlitClient::new(&cfg.xlit_url);
    let xlit_on = rt.block_on(xlit.romanize(&["नमस्ते".to_string()])).contains_key("नमस्ते");
    println!("names: {}", if xlit_on { "IndicXlit (as in the app)" } else { "built-in fallback (xlit service not running)" });

    let mut by_intent: BTreeMap<String, Row> = BTreeMap::new();
    let mut by_script: BTreeMap<&str, Row> = BTreeMap::new();
    let mut confusion: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut field_errors: BTreeMap<String, usize> = BTreeMap::new();
    let mut failures = String::from("expected\tgot\tscript\twrong\tmodel_input\ttext\n");
    let started = Instant::now();

    for c in &cases {
        let ctx = ParseContext { shop_id: "test",
            today: today.clone(),
            customers: &customers,
            items: &items,
            pending_payment: c.pending_amount.map(|a| PendingPayment { txn_id: "t".into(), amount: a }),
            stt_confidence: None,
        };
        let mut d = parser.parse(&c.text, &ctx)?;
        let words = munimji::nlp::naming::words_to_romanize(&d);
        if xlit_on && !words.is_empty() {
            let cands = rt.block_on(xlit.romanize(&words));
            if munimji::nlp::naming::apply_spellings(&mut d, &cands) {
                munimji::nlp::pipeline::finalize(&mut d, &today);
            }
        }
        let intent_ok = d.parsed.intent == c.intent;
        let wrong = if intent_ok { check(c, &d, &items) } else { vec!["intent".into()] };
        let expected = format!("{:?}", c.intent);
        for row in [by_intent.entry(expected.clone()).or_default(), by_script.entry(c.script).or_default()] {
            row.n += 1;
            row.intent_ok += usize::from(intent_ok);
            row.all_ok += usize::from(wrong.is_empty());
            row.asked += usize::from(d.parsed.needs_confirmation);
            row.silent_wrong += usize::from(!wrong.is_empty() && !d.parsed.needs_confirmation);
            row.conf_sum += d.parsed.confidence;
        }
        if !intent_ok {
            *confusion.entry((expected.clone(), format!("{:?}", d.parsed.intent))).or_default() += 1;
        }
        for w in &wrong {
            *field_errors.entry(w.split_whitespace().next().unwrap_or("?").to_string()).or_default() += 1;
        }
        if !wrong.is_empty() {
            let mi = d.prediction.as_ref().map(|p| p.model_input.clone()).unwrap_or_default();
            let _ = writeln!(failures, "{expected}\t{:?}\t{}\t{}\t{mi}\t{}", d.parsed.intent, c.script, wrong.join("; "), c.text);
        }
    }
    let ms = started.elapsed().as_secs_f64() * 1000.0 / cases.len() as f64;

    let total = |rows: &BTreeMap<_, Row>| rows.values().fold(Row::default(), |mut a, r| {
        a.n += r.n; a.intent_ok += r.intent_ok; a.all_ok += r.all_ok; a.asked += r.asked; a.silent_wrong += r.silent_wrong; a.conf_sum += r.conf_sum; a
    });
    let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
    let print = |name: &str, r: &Row| {
        println!("{name:<14} {:>5}  intent {:>5.1}%  all-fields {:>5.1}%  asks {:>5.1}%  wrong-without-asking {:>4.1}%  avg-conf {:.2}",
            r.n, pct(r.intent_ok, r.n), pct(r.all_ok, r.n), pct(r.asked, r.n), pct(r.silent_wrong, r.n), r.conf_sum / r.n.max(1) as f64);
    };
    println!("\n== {} sentences · {ms:.1} ms/sentence ==\n", cases.len());
    for (k, r) in &by_intent { print(k, r); }
    println!();
    for (k, r) in &by_script { print(k, r); }
    println!();
    print("TOTAL", &total(&by_intent));
    println!("\nIntent confusions (expected → got):");
    let mut conf: Vec<_> = confusion.into_iter().collect();
    conf.sort_by(|a, b| b.1.cmp(&a.1));
    for ((e, g), k) in conf.iter().take(12) { println!("  {k:>4}  {e} → {g}"); }
    println!("\nWrong fields (when intent was right):");
    for (f, k) in &field_errors { if f != "intent" { println!("  {k:>4}  {f}"); } }

    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/target");
    let path = format!("{dir}/eval_{set}_failures.tsv");
    std::fs::write(&path, failures)?;
    let t = total(&by_intent);
    let row_json = |r: &Row| serde_json::json!({
        "n": r.n, "intentAccuracy": pct(r.intent_ok, r.n), "allFieldsCorrect": pct(r.all_ok, r.n),
        "asksToConfirm": pct(r.asked, r.n), "wrongWithoutAsking": pct(r.silent_wrong, r.n),
    });
    let report = serde_json::json!({
        "set": set, "sentences": cases.len(), "msPerSentence": ms, "date": today,
        "total": row_json(&t),
        "byIntent": by_intent.iter().map(|(k, r)| (k.clone(), row_json(r))).collect::<serde_json::Map<_, _>>(),
        "byScript": by_script.iter().map(|(k, r)| (k.to_string(), row_json(r))).collect::<serde_json::Map<_, _>>(),
        "confusions": conf.iter().map(|((e, g), k)| serde_json::json!({"expected": e, "got": g, "count": k})).collect::<Vec<_>>(),
    });
    std::fs::write(format!("{dir}/eval_{set}_report.json"), serde_json::to_string_pretty(&report)?)?;
    println!("\nFailures: {path}\nReport:   {dir}/eval_{set}_report.json");
    let _ = Intent::Unknown;
    Ok(())
}
