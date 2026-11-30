//! Finds the customer mentioned and matches them to saved customers.
//! Never guesses: close-but-unclear names become a question ("Sharma ji ya Verma ji?").
use super::phonetic::{phonetic_key, rank_by_key, Candidate};
use crate::domain::Customer;
use crate::nlp::normalizer::transliterate::has_devanagari;
use crate::nlp::types::{CustomerMatch, Token};
use crate::domain::StockItem;
use crate::nlp::vocab::keywords::{HONORIFICS, NAME_WORDS, PERSON_MARKERS_AFTER, PERSON_MARKERS_BEFORE, STOPWORDS, UDHAAR_WORDS};
use crate::nlp::vocab::units::UNIT_WORDS;

const SURE: f64 = 0.8; // accept the match
const CLOSE: f64 = 0.6; // worth asking about
const TIE_GAP: f64 = 0.15; // two candidates this close → ask which one
const BARE_NAME: f64 = 0.9; // a name without "ji" must match almost exactly

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn candidates(customers: &[Customer]) -> Vec<Candidate<'_, Customer>> {
    customers
        .iter()
        .map(|c| {
            let first = c.name.split_whitespace().next().unwrap_or_default();
            let first_hi = c.name_hi.as_deref().and_then(|n| n.split_whitespace().next()).unwrap_or_default();
            let mut keys: Vec<String> = [first, first_hi, &c.name.replace(' ', "")].iter().filter(|k| !k.is_empty()).map(|k| phonetic_key(k)).collect();
            keys.extend(c.aliases.iter().map(|a| phonetic_key(&a.replace(' ', ""))));
            Candidate { value: c, keys }
        })
        .collect()
}

fn resolve(name: &Token, honorific: Option<&Token>, cands: &[Candidate<'_, Customer>]) -> CustomerMatch {
    let name_spoken = match honorific {
        Some(h) => format!("{} {}", capitalize(&name.latin), h.latin),
        None => capitalize(&name.latin),
    };
    let spoken_hi = has_devanagari(&name.orig).then(|| match honorific {
        Some(h) => format!("{} {}", name.orig, h.orig),
        None => name.orig.clone(),
    });
    let ranked = rank_by_key(&name.key, cands);
    let (a, b) = (ranked.first(), ranked.get(1));
    let tie = matches!((a, b), (Some(a), Some(b)) if b.score >= CLOSE && a.score - b.score < TIE_GAP && a.score < 0.95);

    let unresolved = |score: f64| CustomerMatch {
        id: None,
        name_spoken: name_spoken.clone(),
        display: name_spoken.clone(),
        display_hi: spoken_hi.clone(),
        score,
        ambiguous: vec![],
        maybe: None,
        is_new: false,
    };
    match (a, b) {
        (Some(a), _) if a.score >= SURE && !tie => CustomerMatch {
            id: Some(a.value.id.clone()),
            display: a.value.name.clone(),
            display_hi: a.value.name_hi.clone(),
            score: a.score,
            ..unresolved(a.score)
        },
        (Some(a), Some(b)) if tie && a.score >= CLOSE => CustomerMatch { ambiguous: vec![a.value.clone(), b.value.clone()], ..unresolved(a.score) },
        (Some(a), _) if a.score >= CLOSE => CustomerMatch { maybe: Some(a.value.clone()), ..unresolved(a.score) },
        _ => CustomerMatch { is_new: true, ..unresolved(1.0) },
    }
}

/// Could this token be a person's name? Not a function word, number, unit, or catalogue item.
fn could_be_name(t: &Token, items: &[StockItem]) -> bool {
    if t.used || STOPWORDS.contains(&t.key) || UNIT_WORDS.contains_key(&t.key) || t.latin.starts_with(|c: char| c.is_ascii_digit()) || t.latin.len() < 3 {
        return false;
    }
    let item_like = items.iter().any(|it| {
        let mut keys = vec![phonetic_key(&it.item)];
        keys.extend(it.name_hi.iter().map(|h| phonetic_key(h)));
        keys.extend(it.aliases.iter().map(|a| phonetic_key(a)));
        keys.iter().any(|k| super::phonetic::key_similarity(&t.key, k) >= 0.75)
    });
    !item_like && crate::nlp::vocab::numbers::NUMBER_EXACT.get(&t.latin).is_none()
}

fn is_known_item(t: &Token, items: &[StockItem]) -> bool {
    items.iter().any(|it| {
        std::iter::once(it.item.as_str()).chain(it.name_hi.as_deref()).chain(it.aliases.iter().map(String::as_str))
            .any(|w| super::phonetic::key_similarity(&t.key, &phonetic_key(w)) >= 0.8)
    })
}

fn is_number(t: &Token) -> bool {
    t.latin.starts_with(|c: char| c.is_ascii_digit()) || crate::nlp::vocab::numbers::NUMBER_EXACT.contains_key(&t.latin)
}

/// A number (digits or word) at `i` followed by a unit word: "2 kilo", "do packet".
fn starts_quantity_with_unit(tokens: &[Token], i: usize) -> bool {
    let is_number = |t: &Token| t.latin.starts_with(|c: char| c.is_ascii_digit()) || crate::nlp::vocab::numbers::NUMBER_EXACT.contains_key(&t.latin);
    tokens.get(i).is_some_and(is_number) && tokens.get(i + 1).is_some_and(|u| UNIT_WORDS.contains_key(&u.key))
}

pub fn find_customer(tokens: &mut [Token], customers: &[Customer], items: &[StockItem]) -> Option<CustomerMatch> {
    let cands = candidates(customers);
    let credit = tokens.iter().any(|t| UDHAAR_WORDS.contains(&t.key));
    // 1) The word before an honorific: "Sharma ji", "Rekha didi".
    for i in 1..tokens.len() {
        let (name, hon) = (&tokens[i - 1], &tokens[i]);
        let is_name = !name.used && !STOPWORDS.contains(&name.key) && !name.latin.starts_with(|c: char| c.is_ascii_digit());
        if HONORIFICS.contains(&hon.key) && is_name {
            let m = resolve(name, Some(hon), &cands);
            tokens[i - 1].used = true;
            tokens[i].used = true;
            return Some(m);
        }
    }
    // 2) A name marked by grammar instead of an honorific: "Ramesh ne/ko …", "Ramesh ke liye", "for Ramesh".
    for i in 0..tokens.len() {
        let after = tokens.get(i + 1).map(|n| PERSON_MARKERS_AFTER.contains(&n.key) || (n.key == "ke" && tokens.get(i + 2).is_some_and(|l| l.key == "liye" || l.key == "lie"))).unwrap_or(false);
        let before = i > 0 && PERSON_MARKERS_BEFORE.contains(&tokens[i - 1].key);
        // "Ramesh ka 2 kilo atta": possessive + a quantity-with-unit or a known item right after.
        // (Not "bijli ka 1200": a bare amount after "ka" says nothing about a person.)
        // In an udhaar sentence, "Mohan ka 200" / "Mohan ke naam" also name the person.
        let possessive = tokens.get(i + 1).is_some_and(|n| ["ka", "ki", "ke"].contains(&n.key.as_str()))
            && tokens.get(i + 2).is_some_and(|n| {
                starts_quantity_with_unit(tokens, i + 2) || is_known_item(n, items) || (credit && (is_number(n) || NAME_WORDS.contains(&n.key)))
            });
        let named = tokens.get(i + 1).is_some_and(|n| NAME_WORDS.contains(&n.key));
        if (after || before || possessive || (credit && named)) && could_be_name(&tokens[i], items) {
            let m = resolve(&tokens[i], None, &cands);
            tokens[i].used = true;
            return Some(m);
        }
    }
    // 3) Udhaar with no other clue ("udhaar 200 Mohan"): the one word that can only be a name.
    if credit {
        let names: Vec<usize> = (0..tokens.len()).filter(|&i| could_be_name(&tokens[i], items) && !UDHAAR_WORDS.contains(&tokens[i].key)).collect();
        if let [i] = names.as_slice() {
            let m = resolve(&tokens[*i], None, &cands);
            tokens[*i].used = true;
            return Some(m);
        }
    }
    // 4) A bare word that clearly is a saved customer ("Pappu 100 de gaya").
    for i in 0..tokens.len() {
        let t = &tokens[i];
        if t.used || STOPWORDS.contains(&t.key) {
            continue;
        }
        if rank_by_key(&t.key, &cands).first().is_some_and(|best| best.score >= BARE_NAME) {
            let m = resolve(t, None, &cands);
            tokens[i].used = true;
            return Some(m);
        }
    }
    None
}
