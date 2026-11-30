//! Number words → values: "do sau pachaas" = 250, "saadhe teen" = 3.5, "dhai" = 2.5.
use crate::nlp::types::{NumberPhrase, Token};
use crate::nlp::vocab::numbers::{lookup, FRACTIONS, GIVE_VERBS, MODIFIERS, NUMBER_BY_KEY, NUMBER_EXACT};

enum Part {
    /// A number; `digits` = written with digits ("1200"), which never merges with another number.
    Value { value: f64, digits: bool },
    Modifier(f64),
}

/// What token `i` contributes to a number, if anything.
fn part(tokens: &[Token], i: usize) -> Option<Part> {
    let t = &tokens[i];
    if t.latin.starts_with(|c: char| c.is_ascii_digit()) {
        return t.latin.parse().ok().map(|value| Part::Value { value, digits: true });
    }
    if let Some(v) = lookup(&FRACTIONS, &t.latin, &t.key) {
        return Some(Part::Value { value: v, digits: false });
    }
    if let Some(v) = lookup(&MODIFIERS, &t.latin, &t.key) {
        return Some(Part::Modifier(v));
    }
    let n = NUMBER_EXACT.get(&t.latin).or_else(|| NUMBER_BY_KEY.get(&t.key))?;
    // "bhej do", "likh do": here "do" is the verb "give", not 2.
    if t.key == "do" {
        let after_verb = i > 0 && GIVE_VERBS.contains(&tokens[i - 1].key);
        if after_verb || i + 1 == tokens.len() {
            return None;
        }
    }
    Some(Part::Value { value: *n, digits: false })
}

/// Can `v` continue the number built so far? ("do sau" + "pachaas" yes; "2" + "50" no.)
fn can_extend(current: f64, total: f64, v: f64) -> bool {
    if current == 0.0 && total > 0.0 {
        return v < 1000.0;
    }
    if current >= 100.0 {
        return v < 100.0;
    }
    if current >= 20.0 && current % 10.0 == 0.0 {
        return v < 10.0;
    }
    false
}

/// Group consecutive number tokens into phrases. Does not mark tokens used.
pub fn number_phrases(tokens: &[Token]) -> Vec<NumberPhrase> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if part(tokens, i).is_none() {
            i += 1;
            continue;
        }
        let start = i;
        let (mut total, mut current, mut modifier, mut any, mut last_digits) = (0.0, 0.0, 0.0, false, false);
        let mut last_multiplier = false; // previous token was "sau"/"hazaar"
        while i < tokens.len() {
            match part(tokens, i) {
                None => break,
                Some(Part::Modifier(m)) => modifier += m,
                Some(Part::Value { value: v, digits }) => {
                    let is_multiplier = !digits && (v == 100.0 || v >= 1000.0);
                    // "do 1200": digits never extend a number — except right after "sau"/"hazaar"
                    // ("5 sau 50" = 550). Only "sau"/"hazaar" extend digits ("2 hazaar").
                    if any && ((digits && !last_multiplier) || (last_digits && !is_multiplier)) {
                        break;
                    }
                    last_digits = digits;
                    last_multiplier = is_multiplier;
                    if v == 100.0 && !digits {
                        // "sau" = 100, "do sau" = 200, "sawa sau" = 125 (modifier scales the multiplier).
                        current = if current == 0.0 { (1.0 + modifier) * 100.0 } else { current * 100.0 };
                        modifier = 0.0;
                    } else if v >= 1000.0 && !digits {
                        total += if current == 0.0 { (1.0 + modifier) * v } else { current * v };
                        current = 0.0;
                        modifier = 0.0;
                    } else if any && !can_extend(current, total, v) {
                        break;
                    } else {
                        current += v + modifier;
                        modifier = 0.0;
                    }
                    any = true;
                }
            }
            i += 1;
        }
        if any {
            out.push(NumberPhrase { value: total + current, start, end: i - 1 });
        } else if modifier != 0.0 {
            // A modifier with no number after it means "one and a quarter/half": "sawa kilo" = 1.25,
            // "saadhe kilo" = 1.5, "paune kilo" = 0.75.
            out.push(NumberPhrase { value: 1.0 + modifier, start, end: i - 1 });
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::number_phrases;
    use crate::nlp::normalizer::tokenizer::tokenize;

    fn values(s: &str) -> Vec<f64> {
        number_phrases(&tokenize(s)).iter().map(|p| p.value).collect()
    }

    #[test]
    fn hindi_numbers() {
        assert_eq!(values("do sau pachaas"), [250.0]);
        assert_eq!(values("dhai sau"), [250.0]);
        assert_eq!(values("saadhe teen"), [3.5]);
        assert_eq!(values("ढाई सौ"), [250.0]);
        assert_eq!(values("2 50"), [2.0, 50.0]);
        assert_eq!(values("bhej do"), Vec::<f64>::new());
        assert_eq!(values("saat kilo saath rupaye"), [7.0, 60.0]);
        assert_eq!(values("cheeni do 1200 ka"), [2.0, 1200.0]);
        assert_eq!(values("2 hazaar"), [2000.0]);
        assert_eq!(values("5 sau"), [500.0]);
        assert_eq!(values("sawa sau"), [125.0]);
        assert_eq!(values("सवा सौ"), [125.0]);
        assert_eq!(values("paune teen sau"), [275.0]);
        assert_eq!(values("dedh sau"), [150.0]);
        assert_eq!(values("दो हज़ार पांच सौ"), [2500.0]);
        assert_eq!(values("डेढ़ सौ दे दिए"), [150.0]); // "de" (give) is not "dhai"
        assert_eq!(values("sawa hazaar"), [1250.0]);
        assert_eq!(values("sade 5 sau"), [550.0]);
        assert_eq!(values("साढ़े पांच सौ"), [550.0]);
        assert_eq!(values("सारे 5 सौ"), [550.0]); // recogniser's mishearing of साढ़े
        assert_eq!(values("5 सौ 50"), [550.0]);
        assert_eq!(values("2 hazaar 500"), [2500.0]);
        assert_eq!(values("do kilo 1200"), [2.0, 1200.0]);
        assert_eq!(values("sawa kilo"), [1.25]);
        assert_eq!(values("सवा किलो"), [1.25]);
        assert_eq!(values("paune kilo"), [0.75]);
    }
}
