//! Names of NEW items/types, written in Roman letters the way people spell them.
//! The phone writes English words in Devanagari (मिलानो कुकीज़); IndicXlit gives candidate spellings;
//! a candidate that is a known English/brand word wins ("cookies"), else IndicXlit's best.
//! Known items, totals and intent are never touched here.
use std::collections::HashMap;

use super::normalizer::transliterate::has_devanagari;
use super::types::Draft;
use super::vocab::english::is_english_word;

/// Devanagari words in the draft's new names that need a spelling (to ask the service once).
pub fn words_to_romanize(d: &Draft) -> Vec<String> {
    let mut words: Vec<String> = d.items.iter().filter(|i| needs_name(i)).flat_map(|i| name_words(i)).collect();
    words.sort();
    words.dedup();
    words
}

/// Rename new items using the candidates. Returns true when any name changed.
pub fn apply_spellings(d: &mut Draft, candidates: &HashMap<String, Vec<String>>) -> bool {
    let mut changed = false;
    for it in d.items.iter_mut().filter(|i| needs_name(i)) {
        let words = name_words(it);
        let spelled: Vec<String> = words.iter().map(|w| pick(w, candidates)).collect();
        let mut name = spelled.join(" ");
        if let Some(family) = &it.new_type_of {
            name = format!("{name} {family}"); // "aambe mohar chawal": the family word stays the shop's
        }
        if !name.trim().is_empty() && name != it.name {
            it.name = name;
            changed = true;
        }
    }
    changed
}

fn needs_name(i: &crate::nlp::types::ItemMatch) -> bool {
    !i.known && i.variants.is_empty() && i.name_hi.as_deref().is_some_and(has_devanagari)
}

/// The words to spell: all of a new item's words; for a new type, all but the family word (last).
fn name_words(i: &crate::nlp::types::ItemMatch) -> Vec<String> {
    let mut words: Vec<String> = i.name_hi.as_deref().unwrap_or_default().split_whitespace().map(str::to_string).collect();
    if i.new_type_of.is_some() && words.len() > 1 {
        words.pop();
    }
    words.into_iter().filter(|w| has_devanagari(w)).collect()
}

/// Spelling for one word: (1) an IndicXlit candidate that is a known English/brand word ("cookies"),
/// (2) else a brand-list word that sounds the same (बॉर्बन → "bourbon", not offered by IndicXlit),
/// (3) else IndicXlit's best, preferring "sona" over "sonaa" when both are offered.
fn pick(word: &str, candidates: &HashMap<String, Vec<String>>) -> String {
    let Some(c) = candidates.get(word).filter(|c| !c.is_empty()) else {
        return super::vocab::english::display_word(word); // service down: built-in converter
    };
    if let Some(en) = c.iter().find(|s| is_english_word(s)) {
        return en.clone();
    }
    // a candidate that sounds like a known English word ("anion" → onion)
    if let Some(en) = c.iter().find_map(|s| super::vocab::english::sounds_like_english(s)) {
        return en.to_string();
    }
    if let Some(en) = super::vocab::english::english_spelling(word) {
        return en.to_string();
    }
    let top = &c[0];
    if let Some(short) = top.strip_suffix("aa").map(|s| format!("{s}a")).filter(|s| c.contains(s)) {
        return short;
    }
    top.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nlp::types::ItemMatch;

    fn new_item(name: &str, name_hi: &str, type_of: Option<&str>) -> ItemMatch {
        serde_json::from_value(serde_json::json!({
            "name": name, "nameHi": name_hi, "spoken": name, "quantity": 1.0, "unit": null, "known": false, "score": 0.9,
            "start": 0, "end": 1, "stockUnit": null, "usualPrice": null, "newTypeOf": type_of
        }))
        .expect("item json")
    }

    fn draft(items: Vec<ItemMatch>) -> Draft {
        let mut d: Draft = serde_json::from_value(serde_json::json!({
            "parsed": crate::validation::parsed::ParsedUtterance::empty(crate::validation::parsed::Intent::LogSale),
            "transcript": "x", "items": [], "customer": null, "note": null, "pendingPayment": null, "awaiting": null,
            "choices": [], "question": null, "readback": null, "prediction": null, "raw": crate::nlp::types::RawSlots::default()
        }))
        .expect("draft json");
        d.items = items;
        d
    }

    #[test]
    fn english_candidate_wins_and_family_word_stays() {
        let mut d = draft(vec![new_item("milane kukij", "मिलानो कुकीज़", None), new_item("anbe mohar chawal", "आंबे मोहर चावल", Some("chawal"))]);
        assert_eq!(words_to_romanize(&d), vec!["आंबे", "कुकीज़", "मिलानो", "मोहर"]);
        let c: HashMap<String, Vec<String>> = [
            ("मिलानो", vec!["milano"]), ("कुकीज़", vec!["kukiz", "cookies"]), ("आंबे", vec!["aambe"]), ("मोहर", vec!["mohar"]),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.into_iter().map(str::to_string).collect()))
        .collect();
        assert!(apply_spellings(&mut d, &c));
        assert_eq!(d.items[0].name, "milano cookies", "English word preferred over IndicXlit's first guess");
        assert_eq!(d.items[1].name, "aambe mohar chawal");
    }

    #[test]
    fn service_down_falls_back_to_built_in_converter() {
        let mut d = draft(vec![new_item("x", "गुड डे", None)]);
        apply_spellings(&mut d, &HashMap::new());
        assert_eq!(d.items[0].name, "good day");
    }
}
