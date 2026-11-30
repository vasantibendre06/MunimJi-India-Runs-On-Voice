//! Finds item mentions, matches them to the catalogue, and attaches quantities.
//! Clear match → item; close → ask "Ye 'cheeni' tha?" with the 3 closest; unlike anything → new item.
use super::phonetic::{english_sound_key, key_similarity, phonetic_key, rank_by_key, Candidate, Ranked};
use crate::domain::StockItem;
use crate::nlp::normalizer::transliterate::has_devanagari;
use crate::nlp::types::{ItemMatch, ItemSuggestion, Quantity, Token};
use crate::nlp::vocab::keywords::{OF_WORDS, STOPWORDS};

const SURE: f64 = 0.8;
const MAYBE: f64 = 0.55;

pub struct ItemSlots {
    pub items: Vec<ItemMatch>,
    /// Indexes into `items` the owner should confirm.
    pub unsure: Vec<usize>,
    /// Quantities not attached to any item ("Nahi, 3 kilo").
    pub loose_quantities: Vec<Quantity>,
}

fn candidates(items: &[StockItem]) -> Vec<Candidate<'_, StockItem>> {
    items
        .iter()
        .map(|it| {
            let mut words = vec![it.item.clone(), it.item.replace(' ', "")];
            words.extend(it.name_hi.clone());
            words.extend(it.aliases.iter().cloned());
            let mut keys: Vec<String> = words.iter().filter(|w| !w.is_empty()).map(|w| phonetic_key(w.trim())).collect();
            // English aliases as they sound when the recogniser writes them in Devanagari (rice → राइस).
            keys.extend(it.aliases.iter().filter(|a| a.is_ascii()).map(|a| english_sound_key(a.trim())));
            Candidate { value: it, keys }
        })
        .collect()
}

/// A product family with 2+ types ("chawal" → basmati, tukda): matched when only the family is said.
struct Family<'a> {
    keys: Vec<String>,
    members: Vec<&'a StockItem>,
}

fn families(items: &[StockItem]) -> Vec<Family<'_>> {
    let mut out: Vec<(String, Family<'_>)> = Vec::new();
    for it in items.iter().filter(|i| i.family.is_some()) {
        let name = it.family_name().to_string();
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, f)) => f.members.push(it),
            None => {
                let mut words = vec![name.clone()];
                words.extend(it.family_hi.clone());
                words.extend(it.family_aliases.iter().cloned());
                let mut keys: Vec<String> = words.iter().map(|w| phonetic_key(w.trim())).collect();
                keys.extend(it.family_aliases.iter().filter(|a| a.is_ascii()).map(|a| english_sound_key(a)));
                out.push((name, Family { keys, members: vec![it] }));
            }
        }
    }
    out.into_iter().map(|(_, f)| f).collect()
}

fn family_score(key: &str, f: &Family<'_>) -> f64 {
    f.keys.iter().map(|k| key_similarity(key, k)).fold(0.0, f64::max)
}

fn is_free(t: Option<&Token>) -> bool {
    t.is_some_and(|t| !t.used && !STOPWORDS.contains(&t.key))
}

fn best_score(r: &[Ranked<'_, StockItem>]) -> f64 {
    r.first().map(|r| r.score).unwrap_or(0.0)
}

/// `allow_new`: whether unknown words may become new items (sales/restocks) or are ignored (queries).
pub fn find_items(tokens: &mut [Token], catalogue: &[StockItem], quantities: &[Quantity], allow_new: bool) -> ItemSlots {
    let cands = candidates(catalogue);
    let fams = families(catalogue);
    let mut items = Vec::new();
    let mut unsure = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if !is_free(tokens.get(i)) {
            i += 1;
            continue;
        }
        let key = tokens[i].key.clone();
        // "shahnai chawal": leave the type word for the family matcher at the next token.
        // Types can be two words ("ame more chawal", "sona masoori chawal"): look up to two words ahead.
        let family_at = |k: usize| tokens.get(k).filter(|n| is_free(Some(n))).and_then(|n| fams.iter().find(|f| family_score(&n.key, f) >= SURE));
        let leave_for_family = match (family_at(i + 1), family_at(i + 2)) {
            (Some(f), _) => could_be_type(tokens.get(i), f, &cands),
            (None, Some(f)) => could_be_type(tokens.get(i), f, &cands) && could_be_type(tokens.get(i + 1), f, &cands),
            _ => false,
        };
        if leave_for_family {
            i += 1;
            continue;
        }
        if let Some(m) = match_family(tokens, i, &fams, &cands) {
            for t in &mut tokens[m.start..=m.end] {
                t.used = true;
            }
            i = m.end + 1;
            items.push(m);
            continue;
        }
        let mut ranked = rank_by_key(&key, &cands);
        let mut span = 1;
        // Two-word items first ("chai patti").
        if is_free(tokens.get(i + 1)) {
            let pair = rank_by_key(&format!("{key}{}", tokens[i + 1].key), &cands);
            // A two-word name wins ties: "chai patti" beats "chai" (an alias) + "patti".
            if best_score(&pair) >= SURE && best_score(&pair) >= best_score(&ranked) {
                ranked = pair;
                span = 2;
            }
        }
        let score = best_score(&ranked);
        // Unknown words right before a known product are its brand ("good day biscuit"): leave them for
        // the product match below, which turns them into a new type of that product.
        let known_ahead = (1..=2).any(|k| tokens.get(i + k).is_some_and(|t| is_free(Some(t)) && best_score(&rank_by_key(&t.key, &cands)) >= SURE));
        if score < SURE && known_ahead {
            i += 1;
            continue;
        }
        // Unknown words become a new item only when a quantity introduces them ("ek shirt silai").
        // Otherwise they are verbs/fillers ("mile", "mangwaya", "kar do") and stay out of the item list.
        let introduced = quantities.iter().any(|q| q.end + 1 == i || (q.end + 2 == i && i >= 1 && OF_WORDS.contains(&tokens[i - 1].key)));
        if score < MAYBE && !(allow_new && introduced) {
            i += 1;
            continue;
        }
        // Unknown words: a new item/service ("shirt silai") may span two unknown words.
        // The second word may vaguely resemble a product ("color" ~ "aata"); only a clear match stops it.
        if score < MAYBE
            && is_free(tokens.get(i + 1))
            && !is_number_or_unit(&tokens[i + 1])
            && best_score(&rank_by_key(&tokens[i + 1].key, &cands)) < SURE
            && !fams.iter().any(|f| family_score(&tokens[i + 1].key, f) >= SURE)
        {
            span = 2;
        }
        let words = &mut tokens[i..i + span];
        for w in words.iter_mut() {
            w.used = true;
        }
        let spoken = words.iter().map(|w| w.latin.as_str()).collect::<Vec<_>>().join(" ");
        // The NAME is written properly ("हेयर कलर" → "hair color"); `spoken` keeps what was heard.
        let display = words.iter().map(|w| crate::nlp::vocab::english::display_word(&w.orig)).collect::<Vec<_>>().join(" ");
        let spoken_orig = words.iter().map(|w| w.orig.as_str()).collect::<Vec<_>>().join(" ");
        let spoken_hi = has_devanagari(&spoken_orig).then_some(spoken_orig);
        let base = ItemMatch {
            name: display,
            name_hi: spoken_hi,
            spoken,
            quantity: None,
            unit: None,
            known: false,
            score,
            start: i,
            end: i + span - 1,
            stock_unit: None,
            usual_price: None,
            suggestions: vec![],
            variants: vec![],
            rate: None,
            rate_is_new: false,
            new_type_of: None, loose_rate: None, loose_unit: None, loose: false, dozen: false,
        };
        // Brand words before a known product → a new type of it ("good day" + biscuit).
        if let Some(top) = ranked.first().filter(|_| score >= SURE)
            && let Some(brand_start) = brand_before(tokens, i, &cands)
        {
            let product = top.value;
            let brand: Vec<String> = tokens[brand_start..i].iter().map(|t| crate::nlp::vocab::english::display_word(&t.orig)).collect();
            let name = format!("{} {}", brand.join(" "), product.family_name());
            if let Some(existing) = catalogue.iter().find(|c| c.item == name) {
                // already a saved type
                for t in &mut tokens[brand_start..i + span] {
                    t.used = true;
                }
                items.push(ItemMatch {
                    name: existing.item.clone(), name_hi: existing.name_hi.clone(), spoken: name, quantity: None, unit: None, known: true, score: 1.0,
                    start: brand_start, end: i + span - 1, stock_unit: Some(existing.unit), usual_price: existing.usual_price, suggestions: vec![],
                    variants: vec![], rate: existing.rate, rate_is_new: false, new_type_of: None, loose_rate: None, loose_unit: None, loose: false, dozen: false,
                });
            } else {
                for t in &mut tokens[brand_start..i + span] {
                    t.used = true;
                }
                // Hindi spelling kept (for speech, and so the name can be spelled properly later).
                let orig = tokens[brand_start..i + span].iter().map(|t| t.orig.as_str()).collect::<Vec<_>>().join(" ");
                let name_hi = has_devanagari(&orig).then_some(orig);
                items.push(ItemMatch {
                    name: name.clone(), name_hi, spoken: name, quantity: None, unit: None, known: false, score: 0.9,
                    start: brand_start, end: i + span - 1, stock_unit: Some(product.unit), usual_price: None, suggestions: vec![],
                    variants: vec![], rate: None, rate_is_new: false, new_type_of: Some(product.family_name().to_string()), loose_rate: None, loose_unit: None, loose: false, dozen: false,
                });
            }
            i += span;
            continue;
        }
        let m = match ranked.first() {
            Some(top) if score >= SURE => ItemMatch {
                name: top.value.item.clone(),
                name_hi: top.value.name_hi.clone(),
                known: true,
                stock_unit: Some(top.value.unit),
                usual_price: top.value.usual_price,
                rate: top.value.rate,
                ..base
            },
            // "Ye 'x' tha?" only for real-looking words: ≥ 4 letters, or introduced by a quantity.
            // (Short everyday words like "tum" are never guessed as products.)
            // A word much longer than the product it resembles is a different word that merely
            // contains it ("daalchini" ⊃ "chini"): not a suggestion — a new item (if introduced).
            Some(top) if score >= MAYBE && key.len() >= phonetic_key(&top.value.item.replace(' ', "")).len() + 3 => {
                if allow_new && introduced {
                    ItemMatch { score: 0.9, ..base }
                } else {
                    for t in &mut tokens[i..i + span] {
                        t.used = false;
                    }
                    i += span;
                    continue;
                }
            }
            Some(_) if score >= MAYBE && (key.len() >= 4 || introduced) => {
                unsure.push(items.len());
                let suggestions = ranked.iter().take(3).map(|r| ItemSuggestion { item: r.value.item.clone(), name_hi: r.value.name_hi.clone() }).collect();
                ItemMatch { suggestions, ..base }
            }
            Some(_) if score >= MAYBE => {
                // too short to ask about: leave it out instead of inventing an item (and free the word)
                for t in &mut tokens[i..i + span] {
                    t.used = false;
                }
                i += span;
                continue;
            }
            _ => ItemMatch { score: 0.9, ..base },
        };
        items.push(m);
        i += span;
    }
    absorb_family_words(&mut items, catalogue);
    // Loose prices travel with the match, so pricing can switch "40 gram namak" to the ₹/kg rate.
    for it in items.iter_mut() {
        if let Some(stock) = catalogue.iter().find(|c| c.item == it.name) {
            it.loose_rate = stock.loose_rate;
            it.loose_unit = stock.loose_unit;
        }
    }
    let loose_quantities = attach_quantities(tokens, &mut items, quantities);
    ItemSlots { items, unsure, loose_quantities }
}

fn is_number_or_unit(t: &Token) -> bool {
    t.latin.starts_with(|c: char| c.is_ascii_digit())
        || crate::nlp::vocab::numbers::NUMBER_EXACT.contains_key(&t.latin)
        || crate::nlp::vocab::units::UNIT_WORDS.contains_key(&t.key)
}

/// "basmati rice": the family word right after one of its own types is part of that item, not a
/// second "Kaunsa chawal?" line.
fn absorb_family_words(items: &mut Vec<ItemMatch>, catalogue: &[StockItem]) {
    let mut k = 1;
    while k < items.len() {
        let (a, b) = (&items[k - 1], &items[k]);
        let a_family = catalogue.iter().find(|s| s.item == a.name).map(|s| s.family_name().to_string()).or_else(|| a.new_type_of.clone());
        let b_is_family = !b.variants.is_empty() && b.quantity.is_none() && a_family.as_deref() == Some(b.name.as_str());
        if b.start == a.end + 1 && b_is_family {
            let end = b.end;
            items[k - 1].end = end;
            items.remove(k);
        } else {
            k += 1;
        }
    }
}

/// The family word ("chawal", "rice") said without a clear type. A type word right before or after
/// ("basmati chawal", "chawal basmati") resolves it; one type → that type; 2+ → ask "Kaunsa chawal?".
fn match_family(tokens: &[Token], i: usize, fams: &[Family<'_>], cands: &[Candidate<'_, StockItem>]) -> Option<ItemMatch> {
    let key = &tokens[i].key;
    let fam = fams.iter().find(|f| family_score(key, f) >= SURE)?;
    let item_score = rank_by_key(key, cands).first().map(|r| r.score).unwrap_or(0.0);
    if item_score > family_score(key, fam) {
        return None; // the word names a specific type better than the family
    }
    // A type word next to the family word?
    let member_of = |t: Option<&Token>| {
        let t = t.filter(|t| is_free(Some(t)))?;
        fam.members.iter().find(|m| {
            let mut words = vec![m.item.clone()];
            words.extend(m.variant.clone());
            words.extend(m.name_hi.clone());
            words.extend(m.aliases.iter().cloned());
            words.iter().any(|w| key_similarity(&t.key, &phonetic_key(w)) >= SURE)
        })
    };
    let (chosen, start, end) = if let Some(m) = member_of(tokens.get(i + 1)) {
        (Some(*m), i, i + 1)
    } else if let Some(m) = i.checked_sub(1).and_then(|p| member_of(tokens.get(p))) {
        (Some(*m), i - 1, i)
    } else if let Some(p) = i.checked_sub(1).filter(|p| could_be_type(tokens.get(*p), fam, cands)) {
        // one or two type words before the family word
        let from = p.checked_sub(1).filter(|q| could_be_type(tokens.get(*q), fam, cands)).unwrap_or(p);
        return Some(new_type(tokens, from, p, i, fam));
    } else if could_be_type(tokens.get(i + 1), fam, cands) {
        return Some(new_type(tokens, i + 1, i + 1, i, fam));
    } else if fam.members.len() == 1 {
        (fam.members.first().copied(), i, i)
    } else {
        (None, i, i)
    };
    let spoken = tokens[start..=end].iter().map(|t| t.latin.as_str()).collect::<Vec<_>>().join(" ");
    let first = fam.members[0];
    Some(match chosen {
        Some(m) => ItemMatch {
            name: m.item.clone(), name_hi: m.name_hi.clone(), spoken, quantity: None, unit: None, known: true, score: 1.0,
            start, end, stock_unit: Some(m.unit), usual_price: m.usual_price, suggestions: vec![], variants: vec![], rate: m.rate, rate_is_new: false, new_type_of: None, loose_rate: None, loose_unit: None, loose: false, dozen: false,
        },
        None => ItemMatch {
            name: first.family_name().to_string(), name_hi: first.family_hi.clone(), spoken, quantity: None, unit: None, known: false, score: 1.0,
            start, end, stock_unit: Some(first.unit), usual_price: None, suggestions: vec![],
            variants: fam.members.iter().map(|m| ItemSuggestion { item: m.item.clone(), name_hi: m.variant.clone() }).collect(),
            rate: None, rate_is_new: false, new_type_of: None, loose_rate: None, loose_unit: None, loose: false, dozen: false,
        },
    })
}

const OF_WORDS_EN: &[&str] = &["of", "ka", "ke", "ki"];

/// Up to two unclaimed unknown words directly before a product: its brand ("good day", "tata").
fn brand_before(tokens: &[Token], i: usize, cands: &[Candidate<'_, StockItem>]) -> Option<usize> {
    let is_brand_word = |t: &Token| {
        let numeric = t.latin.starts_with(|c: char| c.is_ascii_digit()) || crate::nlp::vocab::numbers::NUMBER_EXACT.contains_key(&t.latin);
        is_free(Some(t)) && !numeric && !crate::nlp::vocab::units::UNIT_WORDS.contains_key(&t.key) && t.latin.len() >= 2
            && best_score(&rank_by_key(&t.key, cands)) < SURE
    };
    let mut start = i;
    while start > 0 && i - start < 2 {
        let t = &tokens[start - 1];
        // a small word inside a brand ("good day": डे = "de") counts only after a real brand word
        let small_inside = !t.used && STOPWORDS.contains(&t.key) && start >= 2 && is_brand_word(&tokens[start - 2]) && i - start == 0;
        if is_brand_word(t) || small_inside {
            start -= 1;
        } else {
            break;
        }
    }
    // A brand is said right after the quantity ("2 packet [of] good day biscuit"), never on its own
    // ("aaj se dahi" is not a brand of dahi).
    let after_quantity = start > 0 && {
        let prev = |k: usize| tokens.get(k).is_some_and(is_number_or_unit);
        prev(start - 1) || (start >= 2 && OF_WORDS_EN.contains(&tokens[start - 1].latin.as_str()) && prev(start - 2))
    };
    (start < i && is_brand_word(&tokens[start]) && after_quantity).then_some(start)
}

/// A word next to the family word that names a type the shop doesn't have yet ("shahnai" chawal):
/// a plain content word — not a number, unit, function word, another product, or the family itself.
fn could_be_type(t: Option<&Token>, fam: &Family<'_>, cands: &[Candidate<'_, StockItem>]) -> bool {
    let Some(t) = t.filter(|t| is_free(Some(t))) else { return false };
    let numeric = t.latin.starts_with(|c: char| c.is_ascii_digit()) || crate::nlp::vocab::numbers::NUMBER_EXACT.contains_key(&t.latin);
    let unit = crate::nlp::vocab::units::UNIT_WORDS.contains_key(&t.key);
    // a vague resemblance ("आंबे" ~ anda) doesn't stop it — only a clear product match does
    !numeric && !unit && t.latin.len() >= 3 && best_score(&rank_by_key(&t.key, cands)) < SURE && family_score(&t.key, fam) < SURE
}

/// "shahnai chawal", "ame more chawal" → a new type of the family: name = "<type words> <family>",
/// rate asked, created on save. `type_from..=type_to` are the type words (one or two).
fn new_type(tokens: &[Token], type_from: usize, type_to: usize, family_at: usize, fam: &Family<'_>) -> ItemMatch {
    let first = fam.members[0];
    let family = first.family_name().to_string();
    let words = &tokens[type_from..=type_to];
    let label = words.iter().map(|t| crate::nlp::vocab::english::display_word(&t.orig)).collect::<Vec<_>>().join(" ");
    let name = format!("{label} {family}");
    let orig = words.iter().map(|t| t.orig.as_str()).collect::<Vec<_>>().join(" ");
    let name_hi = has_devanagari(&orig).then(|| format!("{orig} {}", first.family_hi.clone().unwrap_or_else(|| family.clone())));
    ItemMatch {
        name: name.clone(), name_hi, spoken: name, quantity: None, unit: None, known: false, score: 0.9,
        start: type_from.min(family_at), end: type_to.max(family_at), stock_unit: Some(first.unit), usual_price: None,
        suggestions: vec![], variants: vec![], rate: None, rate_is_new: false, new_type_of: Some(family), loose_rate: None, loose_unit: None, loose: false, dozen: false,
    }
}

/// Quantity right before the item (allowing "ka" between), else right after. Returns leftovers.
fn attach_quantities(tokens: &[Token], items: &mut [ItemMatch], quantities: &[Quantity]) -> Vec<Quantity> {
    let mut free: Vec<Quantity> = quantities.to_vec();
    for it in items.iter_mut() {
        let before = |q: &Quantity| {
            q.end + 1 == it.start
                || (q.end + 2 == it.start && it.start >= 1 && (OF_WORDS.contains(&tokens[it.start - 1].key) || STOPWORDS.contains(&tokens[it.start - 1].key)))
        };
        let pos = free.iter().position(before).or_else(|| free.iter().position(|q| q.start == it.end + 1));
        if let Some(p) = pos {
            let q = free.remove(p);
            it.quantity = Some(q.value);
            it.unit = q.unit;
            it.dozen = q.dozen;
        }
    }
    // "biscuit ka stock 10 packet": not adjacent, but unambiguous.
    let without: Vec<usize> = items.iter().enumerate().filter(|(_, it)| it.quantity.is_none()).map(|(i, _)| i).collect();
    if let ([i], [_]) = (without.as_slice(), free.as_slice()) {
        let q = free.remove(0);
        items[*i].quantity = Some(q.value);
        items[*i].unit = q.unit;
        items[*i].dozen = q.dozen;
    }
    free
}

#[cfg(test)]
mod tests {
    use super::find_items;
    use crate::domain::{StockItem, Unit};
    use crate::nlp::normalizer::tokenizer::tokenize;
    use crate::nlp::slots::quantities::extract_numbers;

    fn shelf() -> Vec<StockItem> {
        let item = |name: &str, aliases: &[&str]| {
            let mut s = StockItem::new(name, Unit::Kg);
            s.aliases = aliases.iter().map(|a| (*a).into()).collect();
            s
        };
        vec![item("daal", &[]), item("chai patti", &["chai", "tea"]), item("tel", &["oil"]), item("chawal", &["rice"]), item("cheeni", &["sugar"])]
    }

    fn names(text: &str) -> Vec<(String, Option<f64>)> {
        let mut t = tokenize(text);
        let n = extract_numbers(&mut t);
        find_items(&mut t, &shelf(), &n.quantities, true).items.into_iter().map(|i| (i.name, i.quantity)).collect()
    }

    #[test]
    fn verbs_are_not_new_items() {
        assert_eq!(names("daal ka stock 15 packet kar do"), [("daal".to_string(), Some(15.0))]);
        assert_eq!(names("daal aur tel diye, 180 cash mein mile"), [("daal".to_string(), None), ("tel".to_string(), None)]);
    }

    #[test]
    fn english_item_words_in_devanagari() {
        assert_eq!(names("दो किलो राइस"), [("chawal".to_string(), Some(2.0))]);
        assert_eq!(names("एक लीटर ऑयल और शुगर"), [("tel".to_string(), Some(1.0)), ("cheeni".to_string(), None)]);
        assert_eq!(names("do kilo rice"), [("chawal".to_string(), Some(2.0))]);
    }

    #[test]
    fn unknown_type_of_a_family_is_a_new_type() {
        let mut shelf = shelf();
        for (name, v) in [("basmati chawal", "Basmati"), ("tukda chawal", "Tukda")] {
            let mut s = StockItem::new(name, Unit::Kg);
            s.family = Some("chawal".into());
            s.family_aliases = vec!["rice".into()];
            s.variant = Some(v.into());
            shelf.push(s);
        }
        let find = |text: &str| {
            let mut t = tokenize(text);
            let n = extract_numbers(&mut t);
            find_items(&mut t, &shelf, &n.quantities, true).items
        };
        let it = &find("do kilo shahnai chawal")[0];
        assert_eq!((it.name.as_str(), it.new_type_of.as_deref(), it.quantity), ("shahnai chawal", Some("chawal"), Some(2.0)));
        let it = &find("do kilo basmati chawal")[0];
        assert_eq!((it.name.as_str(), it.new_type_of.as_deref()), ("basmati chawal", None));
        let it = &find("do kilo chawal")[0];
        assert_eq!(it.variants.len(), 2, "family without type → ask");
    }

    #[test]
    fn new_item_with_quantity_and_two_word_names() {
        assert_eq!(names("ek shirt silai 250 cash"), [("shirt silai".to_string(), Some(1.0))]);
        assert_eq!(names("do packet chai patti"), [("chai patti".to_string(), Some(2.0))]);
    }
}
