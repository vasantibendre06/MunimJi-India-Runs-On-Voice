//! Pure comparison: MunimJi's first guess vs the entry the owner confirmed. No I/O.
use crate::domain::{Customer, StockItem};
use crate::nlp::resolver::phonetic::phonetic_key;
use crate::nlp::types::{Draft, FirstGuess};
use crate::validation::parsed::Intent;

/// A resolver match at least this sure was not a guess → nothing to learn about that word.
const CONFIDENT_MATCH: f64 = 0.95;

#[derive(Debug, Default, PartialEq)]
pub struct Diff {
    pub intent_changed: bool,
    /// The sentence should become an intent example (changed, or the owner answered an intent question).
    pub intent_example: bool,
    pub first_try_correct: bool,
    pub item_aliases: Vec<(String, String)>,
    pub customer_alias: Option<(String, String)>,
    pub fixes: Vec<String>,
}

fn key(s: &str) -> String {
    phonetic_key(&s.replace(' ', ""))
}

fn already_known(spoken: &str, names: impl IntoIterator<Item = String>) -> bool {
    let k = key(spoken);
    names.into_iter().any(|n| key(&n) == k)
}

pub fn compare(first: &FirstGuess, d: &Draft, catalogue: &[StockItem], customers: &[Customer]) -> Diff {
    let p = &d.parsed;
    let mut diff = Diff { intent_changed: first.intent != p.intent, ..Diff::default() };
    diff.intent_example = (diff.intent_changed || first.asked_intent) && !first.model_input.is_empty() && p.intent != Intent::Unknown;
    if diff.intent_changed {
        diff.fixes.push(format!("{:?} → {:?}", first.intent, p.intent));
    }

    // Words the resolver was unsure about that ended up as a saved item ("Ye 'doodh' tha?" → haan).
    for it in &d.items {
        let Some(stock) = catalogue.iter().find(|s| s.item == it.name) else { continue };
        let names = std::iter::once(stock.item.clone()).chain(stock.aliases.iter().cloned()).chain(stock.name_hi.clone());
        if it.score < CONFIDENT_MATCH && it.spoken.chars().count() >= 3 && !already_known(&it.spoken, names) {
            diff.fixes.push(format!("'{}' = {}", it.spoken, it.name));
            diff.item_aliases.push((it.spoken.clone(), it.name.clone()));
        }
    }

    // A spoken name that the owner resolved to a saved customer.
    if let (Some(c), Some(id)) = (&d.customer, p.customer.as_ref().and_then(|c| c.id.clone()))
        && let Some(saved) = customers.iter().find(|x| x.id == id)
    {
        let names = std::iter::once(saved.name.clone()).chain(saved.name_hi.clone()).chain(saved.aliases.iter().cloned())
            .chain(saved.name.split_whitespace().next().map(str::to_string));
        let spoken_first = c.name_spoken.split_whitespace().next().unwrap_or_default().to_string();
        let resolved_by_owner = first.customer_id.as_deref() != Some(id.as_str()) || c.score < CONFIDENT_MATCH;
        if resolved_by_owner && spoken_first.chars().count() >= 3 && !already_known(&spoken_first, names) {
            diff.fixes.push(format!("'{}' = {}", spoken_first, saved.name));
            diff.customer_alias = Some((spoken_first, id.clone()));
        }
    }

    let items_now: Vec<(String, Option<f64>)> = p.items.iter().map(|i| (i.name.clone(), i.quantity)).collect();
    if items_now != first.items {
        diff.fixes.push("items".into());
    }
    let customer_same = first.customer_id == p.customer.as_ref().and_then(|c| c.id.clone());
    if !customer_same {
        diff.fixes.push("customer".into());
    }
    if first.amount != p.amount {
        diff.fixes.push(format!("amount {:?} → {:?}", first.amount, p.amount));
    }
    if first.method != p.payment_method {
        diff.fixes.push("payment".into());
    }
    diff.first_try_correct = diff.fixes.is_empty();
    diff
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::seed::catalogue;
    use crate::validation::parsed::ParsedUtterance;

    fn draft(intent: Intent) -> Draft {
        serde_json::from_value(serde_json::json!({
            "parsed": ParsedUtterance::empty(intent), "transcript": "x", "items": [], "customer": null, "note": null,
            "pendingPayment": null, "awaiting": null, "choices": [], "question": null, "readback": null, "prediction": null,
            "raw": crate::nlp::types::RawSlots::default()
        }))
        .expect("draft json")
    }

    #[test]
    fn intent_change_is_an_example_and_not_first_try() {
        let mut d = draft(Intent::LogSale);
        let first = FirstGuess { intent: Intent::LogRestock, model_input: "सामान संख्या".into(), asked_intent: false, customer_id: None,
            customer_spoken: None, items: vec![], amount: None, method: None };
        d.first_guess = Some(first.clone());
        let diff = compare(&first, &d, &catalogue(None), &[]);
        assert!(diff.intent_changed && diff.intent_example && !diff.first_try_correct);
    }

    #[test]
    fn unchanged_guess_is_first_try() {
        let d = draft(Intent::LogSale);
        let first = FirstGuess::of(&d);
        let diff = compare(&first, &d, &catalogue(None), &[]);
        assert!(diff.first_try_correct && !diff.intent_example);
    }
}
