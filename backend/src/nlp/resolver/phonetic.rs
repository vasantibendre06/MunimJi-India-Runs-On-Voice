//! Phonetic keys and fuzzy similarity for matching spoken words to saved names.
use crate::nlp::normalizer::transliterate::transliterate;

/// Collapse Hinglish spelling variety into one key:
/// chaawal / chawal / chaval / चावल → "caval"; sharma / sharmaa / शर्मा → "sarma".
pub fn phonetic_key(word: &str) -> String {
    let mut s: String = transliterate(word).to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    for (from, to) in [
        ("chh", "c"), ("ch", "c"), ("sh", "s"), ("kh", "k"), ("gh", "g"), ("jh", "j"),
        ("th", "t"), ("dh", "d"), ("ph", "f"), ("bh", "b"), ("ck", "k"), ("q", "k"), ("z", "j"), ("w", "v"),
        ("ee", "i"), ("ii", "i"), ("oo", "u"), ("uu", "u"), ("aa", "a"), ("ai", "e"), ("ae", "e"), ("au", "o"),
    ] {
        s = s.replace(from, to);
    }
    // Collapse doubled letters (atta → ata). Digits are kept as-is: "200" stays "200".
    let mut out = String::with_capacity(s.len());
    let mut prev: Option<char> = None;
    for c in s.chars() {
        if c.is_ascii_alphabetic() && prev == Some(c) {
            continue;
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

/// How an English word sounds when written in Devanagari by the recogniser: "rice" → राइस → "raais".
/// Applied to Latin aliases only (rice, oil, sugar, soap, tea…) so English words spoken in a Hindi
/// sentence still match. Rough English spelling → sound rules, then the usual phonetic key.
pub fn english_sound_key(word: &str) -> String {
    let w = word.to_lowercase();
    if !w.chars().all(|c| c.is_ascii_alphabetic()) {
        return phonetic_key(&w);
    }
    let mut s = w;
    for (from, to) in [
        ("alt", "olt"), ("all", "ol"), ("alk", "ok"),
        ("ight", "ait"), ("ice", "ais"), ("ike", "aik"), ("ime", "aim"), ("ine", "ain"),
        ("oo", "u"), ("ea", "i"), ("ee", "i"), ("oa", "o"), ("ou", "o"), ("oi", "oya"), ("ay", "e"), ("x", "ks"),
    ] {
        s = s.replace(from, to);
    }
    // Soft c (rice, cereal) vs hard c (cake, coffee); "ch" is left for phonetic_key.
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        let next = chars.get(i + 1).copied();
        if c == 'c' && next != Some('h') {
            out.push(if matches!(next, Some('e' | 'i' | 'y')) { 's' } else { 'k' });
        } else {
            out.push(c);
        }
    }
    // Syllabic "-le": consonant + "le(s)" at the end sounds like "-al(s)" (noodles → नूडल्स, bottle → बॉटल).
    for (suffix, sound) in [("les", "als"), ("le", "al")] {
        if out.len() > suffix.len() + 1
            && out.ends_with(suffix)
            && !out[..out.len() - suffix.len()].ends_with(['a', 'e', 'i', 'o', 'u'])
        {
            out.truncate(out.len() - suffix.len());
            out.push_str(sound);
            break;
        }
    }
    // Silent final "e" after a consonant (rate, cake), and final "y" sounds like "i" (dairy).
    if out.len() > 3 && out.ends_with('e') && !out[..out.len() - 1].ends_with(['a', 'e', 'i', 'o', 'u']) {
        out.pop();
    }
    if out.len() > 2 && out.ends_with('y') {
        out.pop();
        out.push('i');
    }
    phonetic_key(&out)
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// 0..1 similarity between two phonetic keys.
pub fn key_similarity(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let max = a.chars().count().max(b.chars().count()) as f64;
    1.0 - levenshtein(a, b) as f64 / max
}

/// A matchable thing with all the keys it can be called by.
pub struct Candidate<'a, T> {
    pub value: &'a T,
    pub keys: Vec<String>,
}

pub struct Ranked<'a, T> {
    pub value: &'a T,
    pub score: f64,
}

/// Candidates ranked by their best-matching key, best first.
pub fn rank_by_key<'a, T>(key: &str, candidates: &[Candidate<'a, T>]) -> Vec<Ranked<'a, T>> {
    let mut out: Vec<Ranked<'a, T>> = candidates
        .iter()
        .map(|c| Ranked { value: c.value, score: c.keys.iter().map(|k| key_similarity(key, k)).fold(0.0, f64::max) })
        .collect();
    out.sort_by(|x, y| y.score.total_cmp(&x.score));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings_meet() {
        assert_eq!(phonetic_key("chaawal"), phonetic_key("चावल"));
        assert_eq!(phonetic_key("chawal"), phonetic_key("chaval"));
        assert_eq!(phonetic_key("Sharma"), phonetic_key("शर्मा"));
        assert_eq!(phonetic_key("200"), "200");
        assert!(key_similarity(&phonetic_key("sharma"), &phonetic_key("verma")) < 0.8);
    }

    #[test]
    fn english_words_written_in_devanagari_meet() {
        for (english, devanagari) in [("rice", "राइस"), ("oil", "ऑयल"), ("sugar", "शुगर"), ("milk", "मिल्क"), ("soap", "सोप"), ("egg", "एग"), ("tea", "टी"), ("noodles", "नूडल्स")] {
            let sim = key_similarity(&english_sound_key(english), &phonetic_key(devanagari));
            assert!(sim >= 0.8, "{english} vs {devanagari}: {} vs {} = {sim}", english_sound_key(english), phonetic_key(devanagari));
        }
    }
}
