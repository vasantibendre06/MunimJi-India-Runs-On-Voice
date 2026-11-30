//! Replace entities with placeholders before the intent model sees a sentence:
//! "teen kilo aata, Verma ji ka" → "संख्या kilo सामान व्यक्ति ji ka".
//! Without this, names and items dominate similarity (measured: 71% → 95% held-out accuracy).
//! The same function is applied to training examples and to live utterances.
use super::normalizer::tokenizer::tokenize;
use super::resolver::customers::find_customer;
use super::resolver::items::find_items;
use super::slots::numbers::number_phrases;
use crate::domain::{Customer, StockItem};

pub const PERSON: &str = "व्यक्ति";
pub const ITEM: &str = "सामान";
pub const NUMBER: &str = "संख्या";

pub fn delexicalize(text: &str, customers: &[Customer], items: &[StockItem]) -> String {
    let mut tokens = tokenize(text);
    let mut placeholder: Vec<Option<&str>> = vec![None; tokens.len()];

    for p in number_phrases(&tokens) {
        for slot in &mut placeholder[p.start..=p.end] {
            *slot = Some(NUMBER);
        }
        for t in &mut tokens[p.start..=p.end] {
            t.used = true;
        }
    }
    // Customer: the name token only (the honorific stays, it carries meaning).
    let before: Vec<bool> = tokens.iter().map(|t| t.used).collect();
    if find_customer(&mut tokens, customers, items).is_some()
        && let Some(i) = tokens.iter().zip(&before).position(|(t, was)| t.used && !was)
    {
        placeholder[i] = Some(PERSON);
    }
    // Known catalogue items only; unknown words stay (they may be the meaning, e.g. "bijli bill").
    let found = find_items(&mut tokens, items, &[], false);
    // A product family said without its type ("चावल" when there's basmati + tukda) is an item too.
    for it in found.items.iter().filter(|it| it.known || !it.variants.is_empty()) {
        for slot in &mut placeholder[it.start..=it.end] {
            *slot = Some(ITEM);
        }
    }

    let mut out: Vec<&str> = Vec::with_capacity(tokens.len());
    for (t, p) in tokens.iter().zip(&placeholder) {
        match p {
            // Collapse runs ("do sau pachaas" → one संख्या).
            Some(ph) if out.last() == Some(ph) => {}
            Some(ph) => out.push(ph),
            None => out.push(&t.orig),
        }
    }
    out.join(" ")
}
