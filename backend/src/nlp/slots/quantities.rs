//! Splits numbers into quantities ("do kilo") and money ("200 ka", "300 rupaye").
use super::numbers::number_phrases;
use crate::nlp::types::{AmountCandidate, NumberPhrase, Quantity, RateCandidate, Token};
use crate::nlp::vocab::keywords::{AFTER_WORDS, DATE_WORDS, DAY_WORDS, OF_WORDS, PER_WORDS, RATE_WORDS, RUPEE_WORDS, TOTAL_WORDS};
use crate::nlp::vocab::units::UNIT_WORDS;

/// "do maggi" is a count; "350 saaman" is money.
const SMALL_COUNT: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateNumberKind {
    /// "15 tarikh"
    DayOfMonth,
    /// "3 din baad"
    DaysFromNow,
}

#[derive(Debug, Clone, Copy)]
pub struct DateNumber {
    pub phrase: NumberPhrase,
    pub kind: DateNumberKind,
}

#[derive(Debug, Default)]
pub struct NumberSlots {
    pub quantities: Vec<Quantity>,
    /// Best first: "total 240" (4) > "rupaye" (3) > "200 ka" (2) > bare number (1); ties → larger.
    pub amounts: Vec<AmountCandidate>,
    pub dates: Vec<DateNumber>,
    /// Per-unit prices ("110 rupaye kilo", "110 ke bhav").
    pub rates: Vec<RateCandidate>,
}

/// Is the number at [start, end] a per-unit price? Returns (unit, last token index of the phrase).
/// Patterns: N rupaye UNIT · N rupaye per/ka UNIT · N per/ka UNIT (only after "rupaye" or a rate word)
///           N ke bhav / N wala · rate/bhav N.
/// Returns (unit the price is per, multiplier of that unit word, last token). The multiplier turns
/// "120 rupaye dozen" into ₹10 per piece and "30 rupaye paav" into ₹120 per kilo.
fn rate_phrase(tokens: &[Token], start: usize, end: usize) -> Option<(Option<crate::domain::Unit>, f64, usize)> {
    let at = |i: usize| tokens.get(i);
    let unit_at = |i: usize| at(i).and_then(|t| UNIT_WORDS.get(&t.key)).map(|u| (u.unit, u.mult));
    let mut i = end + 1;
    let had_rupee = in_set(at(i), &RUPEE_WORDS);
    if had_rupee {
        i += 1;
    }
    if had_rupee {
        if let Some((u, m)) = unit_at(i) {
            return Some((Some(u), m, i)); // "110 rupaye kilo", "120 rupaye dozen"
        }
        if in_set(at(i), &PER_WORDS) && let Some((u, m)) = unit_at(i + 1) {
            return Some((Some(u), m, i + 1)); // "110 rupaye per kilo"
        }
    }
    // "110 per kilo" (not "110 ka kilo": that could be "200 ka 1 kilo"-style money)
    if at(end + 1).is_some_and(|t| ["per", "prati"].iter().any(|w| crate::nlp::resolver::phonetic::phonetic_key(w) == t.key))
        && let Some((u, m)) = unit_at(end + 2)
    {
        return Some((Some(u), m, end + 2));
    }
    // "110 ke bhav", "110 wala", "110 rupaye wala"
    if in_set(at(i), &RATE_WORDS) {
        return Some((None, 1.0, i));
    }
    if in_set(at(i), &PER_WORDS) && in_set(at(i + 1), &RATE_WORDS) {
        return Some((None, 1.0, i + 1));
    }
    // "rate 110", "bhav 110"
    if start > 0 && in_set(at(start - 1), &RATE_WORDS) {
        return Some((None, 1.0, if had_rupee { end + 1 } else { end }));
    }
    None
}

fn in_set(t: Option<&Token>, set: &std::collections::HashSet<String>) -> bool {
    t.is_some_and(|t| set.contains(&t.key))
}

fn is_content_word(t: &Token) -> bool {
    !t.used && !is_number_like(t) && !crate::nlp::vocab::keywords::STOPWORDS.contains(&t.key) && !crate::nlp::vocab::keywords::HONORIFICS.contains(&t.key)
}

fn is_number_like(t: &Token) -> bool {
    t.latin.starts_with(|c: char| c.is_ascii_digit()) || RUPEE_WORDS.contains(&t.key) || OF_WORDS.contains(&t.key)
}

pub fn extract_numbers(tokens: &mut [Token]) -> NumberSlots {
    let mut slots = NumberSlots::default();
    for p in number_phrases(tokens) {
        let next = tokens.get(p.end + 1);
        let prev = p.start.checked_sub(1).and_then(|i| tokens.get(i));
        let unit = next.and_then(|n| UNIT_WORDS.get(&n.key)).copied();
        let mut claim_to = p.end;

        if let Some((rate_unit, mult, last)) = rate_phrase(tokens, p.start, p.end) {
            // "110 rupaye kilo", "110 ka kilo", "110 ke bhav", "rate 110": a per-unit price, not a total.
            // Per dozen / per paav → per piece / per kilo (₹120/dozen = ₹10/piece).
            slots.rates.push(RateCandidate { value: p.value / mult, unit: rate_unit, start: p.start, end: last });
            claim_to = last;
            if p.start > 0 && RATE_WORDS.contains(&tokens[p.start - 1].key) {
                tokens[p.start - 1].used = true;
            }
        } else if let Some(u) = unit {
            slots.quantities.push(Quantity { value: p.value * u.mult, unit: Some(u.unit), start: p.start, end: p.end + 1, dozen: u.mult == 12.0 });
            claim_to = p.end + 1;
        } else if in_set(next, &DATE_WORDS) {
            slots.dates.push(DateNumber { phrase: p, kind: DateNumberKind::DayOfMonth });
            claim_to = p.end + 1;
        } else if in_set(next, &DAY_WORDS) && in_set(tokens.get(p.end + 2), &AFTER_WORDS) {
            slots.dates.push(DateNumber { phrase: p, kind: DateNumberKind::DaysFromNow });
            claim_to = p.end + 2;
        } else if in_set(prev, &TOTAL_WORDS) || (in_set(prev, &RUPEE_WORDS) && p.start >= 2 && in_set(tokens.get(p.start - 2), &TOTAL_WORDS)) {
            // "total 240", "total amount 500", "kul 300 rupaye" — the bill amount.
            slots.amounts.push(AmountCandidate { value: p.value, strength: 4, start: p.start, end: p.end });
            if in_set(next, &RUPEE_WORDS) {
                claim_to = p.end + 1;
            }
        } else if in_set(next, &RUPEE_WORDS) || in_set(prev, &RUPEE_WORDS) {
            slots.amounts.push(AmountCandidate { value: p.value, strength: 3, start: p.start, end: p.end });
            if in_set(next, &RUPEE_WORDS) {
                claim_to = p.end + 1;
            }
            if in_set(prev, &RUPEE_WORDS) {
                tokens[p.start - 1].used = true;
            }
        } else if in_set(next, &OF_WORDS) {
            slots.amounts.push(AmountCandidate { value: p.value, strength: 2, start: p.start, end: p.end });
        } else if p.value <= SMALL_COUNT && (next.is_some_and(|n| !n.used && !is_number_like(n)) || prev.is_some_and(is_content_word)) {
            // "do maggi" (count before the item) or "anda do, 80 ka" (count right after it).
            slots.quantities.push(Quantity { value: p.value, unit: None, start: p.start, end: p.end, dozen: false });
        } else {
            slots.amounts.push(AmountCandidate { value: p.value, strength: 1, start: p.start, end: p.end });
        }
        let last = tokens.len() - 1;
        for t in &mut tokens[p.start..=claim_to.min(last)] {
            t.used = true;
        }
    }
    // A unit with no number: "kilo chawal" = 1 kg, "paav" = 0.25 kg, "darjan" = 12.
    // Not single letters ("g", "l"): alone they are part of names ("Parle-G"), not units.
    for t in tokens.iter_mut() {
        if t.latin.len() <= 1 {
            continue;
        }
        if let (false, Some(u)) = (t.used, UNIT_WORDS.get(&t.key)) {
            slots.quantities.push(Quantity { value: u.mult, unit: Some(u.unit), start: t.i, end: t.i, dozen: u.mult == 12.0 });
            t.used = true;
        }
    }
    slots.amounts.sort_by(|a, b| b.strength.cmp(&a.strength).then(b.value.total_cmp(&a.value)));
    slots
}

#[cfg(test)]
mod tests {
    use super::extract_numbers;
    use crate::domain::Unit;
    use crate::nlp::normalizer::tokenizer::tokenize;

    #[test]
    fn quantity_vs_amount() {
        let mut t = tokenize("do kilo chawal aur 200 ka cheeni");
        let s = extract_numbers(&mut t);
        assert_eq!(s.quantities[0].value, 2.0);
        assert_eq!(s.quantities[0].unit, Some(Unit::Kg));
        assert_eq!(s.amounts[0].value, 200.0);

        let mut t = tokenize("2 packet maggi 30 rupaye, total 73");
        assert_eq!(extract_numbers(&mut t).amounts[0].value, 73.0);
        let mut t = tokenize("टोटल अमाउंट 240");
        assert_eq!(extract_numbers(&mut t).amounts[0].value, 240.0);

        // per-unit prices are rates, not totals, and add no quantity
        for text in ["2 kilo basmati 110 rupaye kilo", "2 kilo basmati 110 ke bhav", "2 kilo basmati rate 110", "2 kilo basmati 110 per kg"] {
            let mut t = tokenize(text);
            let s = extract_numbers(&mut t);
            assert_eq!(s.rates.len(), 1, "{text}");
            assert_eq!(s.rates[0].value, 110.0, "{text}");
            assert!(s.amounts.is_empty(), "{text}");
            assert_eq!(s.quantities.len(), 1, "{text}");
        }

        let mut t = tokenize("ek darjan anda, paav daal");
        let s = extract_numbers(&mut t);
        assert_eq!((s.quantities[0].value, s.quantities[0].unit), (12.0, Some(Unit::Pcs)));
        assert_eq!((s.quantities[1].value, s.quantities[1].unit), (0.25, Some(Unit::Kg)));
    }
}
