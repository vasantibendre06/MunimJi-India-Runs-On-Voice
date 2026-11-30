//! Text → tokens. Splits on punctuation, separates digits from letters ("200ka" → "200 ka"),
//! normalises "₹" and "8,400", and drops the wake phrase "Khata likh lo".
use super::transliterate::{has_devanagari, transliterate};
use crate::nlp::resolver::phonetic::phonetic_key;
use crate::nlp::types::Token;

const WAKE_LEAD: &[&str] = &["kata", "mere", "me", "ye", "is", "ise", "isko"];
/// Openers that carry no meaning: "Arre…", "Suno…", "Bhai…".
/// Not "haan"/"ok": those are replies and must survive tokenisation.
static FILLERS: std::sync::LazyLock<std::collections::HashSet<String>> = std::sync::LazyLock::new(|| {
    ["arre", "are", "suno", "bhai", "acha", "accha", "dekho", "अरे", "सुनो", "भाई", "अच्छा", "देखो"].iter().map(|w| phonetic_key(w)).collect()
});

fn is_separator(c: char) -> bool {
    c.is_whitespace() || ",.!?।;:\"'()-–—/".contains(c)
}

/// "200ka" → ["200", "ka"]; "2.5kg" → ["2.5", "kg"].
fn split_alnum(latin: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut cur_digit = false;
    for c in latin.chars() {
        let is_digit = c.is_ascii_digit() || (c == '.' && cur_digit && !cur.contains('.'));
        let is_alpha = c.is_ascii_alphabetic();
        if !is_digit && !is_alpha {
            if !cur.is_empty() {
                parts.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if !cur.is_empty() && is_digit != cur_digit {
            parts.push(std::mem::take(&mut cur));
        }
        cur_digit = is_digit;
        cur.push(c);
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    parts.into_iter().map(|p| p.trim_end_matches('.').to_string()).filter(|p| !p.is_empty()).collect()
}

/// Removes thousands separators inside numbers ("8,400" → "8400").
fn strip_digit_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let between_digits = c == ',' && i > 0 && chars[i - 1].is_ascii_digit() && chars.get(i + 1).is_some_and(char::is_ascii_digit);
        if !between_digits {
            out.push(c);
        }
    }
    out
}

pub fn tokenize(text: &str) -> Vec<Token> {
    let text = strip_digit_commas(&text.replace('₹', " rs "));
    let mut tokens = Vec::new();
    for word in text.split(is_separator).filter(|w| !w.is_empty()) {
        let latin = transliterate(word).to_lowercase();
        for part in split_alnum(&latin) {
            let keep_script = has_devanagari(word) && !part.chars().any(|c| c.is_ascii_digit());
            tokens.push(Token { i: 0, orig: if keep_script { word.to_string() } else { part.clone() }, key: phonetic_key(&part), latin: part, used: false });
        }
    }
    let lead = tokens.iter().take_while(|t| FILLERS.contains(&t.key)).count();
    let mut tokens = drop_wake_phrase(tokens.into_iter().skip(lead).collect());
    for (i, t) in tokens.iter_mut().enumerate() {
        t.i = i;
    }
    tokens
}

/// "Khata likh lo, …" / "likh lo …" at the start is a wake phrase, not content.
fn drop_wake_phrase(tokens: Vec<Token>) -> Vec<Token> {
    let lead: Vec<&str> = tokens.iter().take(4).map(|t| t.key.as_str()).collect();
    let at = lead.iter().enumerate().position(|(i, k)| *k == "lik" && lead.get(i + 1).is_some_and(|n| ["lo", "do", "lijie", "lije"].contains(n)));
    match at {
        Some(at) if lead[..at].iter().all(|k| WAKE_LEAD.contains(k)) => tokens.into_iter().skip(at + 2).collect(),
        _ => tokens,
    }
}

#[cfg(test)]
mod tests {
    use super::tokenize;

    #[test]
    fn splits_and_drops_wake_phrase() {
        let t: Vec<String> = tokenize("Khata likh lo, 200ka cheeni, ₹8,400").into_iter().map(|t| t.latin).collect();
        assert_eq!(t, ["200", "ka", "cheeni", "rs", "8400"]);
        let t: Vec<String> = tokenize("Arre suno khata likh lo, cheeni").into_iter().map(|t| t.latin).collect();
        assert_eq!(t, ["cheeni"]);
        let t: Vec<String> = tokenize("अरे खाता लिख लो, चीनी").into_iter().map(|t| t.latin).collect();
        assert_eq!(t, ["cheenee"]);
        let t: Vec<String> = tokenize("bhai do sabun").into_iter().map(|t| t.latin).collect();
        assert_eq!(t, ["do", "sabun"]);
    }

    #[test]
    fn keeps_devanagari_for_display() {
        let t = tokenize("शर्मा जी");
        assert_eq!(t[0].orig, "शर्मा");
        assert_eq!(t[0].latin, "sharmaa");
    }
}
