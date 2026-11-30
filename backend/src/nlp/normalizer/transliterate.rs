//! Devanagari → simple Latin (Hinglish style).
//! Android's hi-IN recogniser returns Devanagari; typed input is usually Latin. Matching runs on one
//! Latin form, so "चावल", "chawal" and "chaawal" all meet (see `resolver::phonetic`).

const VIRAMA: char = '\u{094D}';
const NUKTA: char = '\u{093C}';

fn vowel(c: char) -> Option<&'static str> {
    Some(match c {
        'अ' => "a", 'आ' => "aa", 'इ' => "i", 'ई' => "ee", 'उ' => "u", 'ऊ' => "oo", 'ऋ' => "ri",
        'ए' => "e", 'ऐ' => "ai", 'ओ' => "o", 'औ' => "au", 'ऑ' => "o", 'ऍ' => "e",
        _ => return None,
    })
}

fn matra(c: char) -> Option<&'static str> {
    Some(match c {
        'ा' => "aa", 'ि' => "i", 'ी' => "ee", 'ु' => "u", 'ू' => "oo", 'ृ' => "ri",
        'े' => "e", 'ै' => "ai", 'ो' => "o", 'ौ' => "au", 'ॉ' => "o", 'ॅ' => "e",
        _ => return None,
    })
}

fn consonant(c: char) -> Option<&'static str> {
    Some(match c {
        'क' => "k", 'ख' => "kh", 'ग' => "g", 'घ' => "gh", 'ङ' => "n",
        'च' => "ch", 'छ' => "chh", 'ज' => "j", 'झ' => "jh", 'ञ' => "n",
        'ट' => "t", 'ठ' => "th", 'ड' => "d", 'ढ' => "dh", 'ण' => "n",
        'त' => "t", 'थ' => "th", 'द' => "d", 'ध' => "dh", 'न' => "n",
        'प' => "p", 'फ' => "ph", 'ब' => "b", 'भ' => "bh", 'म' => "m",
        'य' => "y", 'र' => "r", 'ल' => "l", 'व' => "v", 'श' => "sh", 'ष' => "sh", 'स' => "s", 'ह' => "h", 'ळ' => "l",
        // precomposed nukta letters
        '\u{0958}' => "k", '\u{0959}' => "kh", '\u{095A}' => "g", '\u{095B}' => "z", '\u{095C}' => "r", '\u{095D}' => "rh", '\u{095E}' => "f", '\u{095F}' => "y",
        _ => return None,
    })
}

/// Consonant followed by a separate nukta sign.
fn with_nukta(c: char) -> Option<&'static str> {
    Some(match c {
        'क' => "k", 'ख' => "kh", 'ग' => "g", 'ज' => "z", 'ड' => "r", 'ढ' => "rh", 'फ' => "f", 'य' => "y",
        _ => return None,
    })
}

fn other(c: char) -> Option<&'static str> {
    Some(match c {
        'ं' | 'ँ' => "n",
        'ः' => "h",
        '०' => "0", '१' => "1", '२' => "2", '३' => "3", '४' => "4",
        '५' => "5", '६' => "6", '७' => "7", '८' => "8", '९' => "9",
        _ => return None,
    })
}

pub fn is_devanagari(c: char) -> bool {
    ('\u{0900}'..='\u{097F}').contains(&c)
}

pub fn has_devanagari(s: &str) -> bool {
    s.chars().any(is_devanagari)
}

fn transliterate_word(chars: &[char]) -> String {
    let mut out = String::new();
    let mut ends_with_inherent_a = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(base) = consonant(c) {
            let mut base = base;
            let mut j = i + 1;
            if chars.get(j) == Some(&NUKTA) {
                base = with_nukta(c).unwrap_or(base);
                j += 1;
            }
            out.push_str(base);
            match chars.get(j) {
                Some(&VIRAMA) => {
                    ends_with_inherent_a = false;
                    i = j + 1;
                }
                Some(&m) if matra(m).is_some() => {
                    out.push_str(matra(m).unwrap_or_default());
                    ends_with_inherent_a = false;
                    i = j + 1;
                }
                _ => {
                    out.push('a');
                    ends_with_inherent_a = true;
                    i = j;
                }
            }
            continue;
        }
        ends_with_inherent_a = false;
        if let Some(s) = vowel(c).or_else(|| other(c)).or_else(|| matra(c)) {
            out.push_str(s);
        } else if c != NUKTA && c != VIRAMA {
            out.push(c);
        }
        i += 1;
    }
    // Schwa deletion: Hindi drops a word-final inherent "a" (चावल → chaaval), except in tiny words.
    if ends_with_inherent_a && out.len() > 2 {
        out.pop();
    }
    out
}

/// Transliterate every Devanagari run; Latin text passes through unchanged.
pub fn transliterate(text: &str) -> String {
    if !has_devanagari(text) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut run: Vec<char> = Vec::new();
    for c in text.chars() {
        if is_devanagari(c) {
            run.push(c);
        } else {
            if !run.is_empty() {
                out.push_str(&transliterate_word(&run));
                run.clear();
            }
            out.push(c);
        }
    }
    if !run.is_empty() {
        out.push_str(&transliterate_word(&run));
    }
    out
}

/// Readable Latin spelling for names created from Devanagari (shown on screen and bills):
/// "शहनाई" → "shahanaaee" → "shahanai". Matching never uses this; it uses phonetic keys.
pub fn pretty_latin(word: &str) -> String {
    if !has_devanagari(word) {
        return word.to_lowercase(); // already Latin ("good day"): keep it exactly as said
    }
    let mut s = transliterate(word).to_lowercase();
    // anusvara before a lip sound is "m": आंबे → aambe, चंपा → champa
    for (from, to) in [("nb", "mb"), ("np", "mp"), ("nbh", "mbh"), ("nph", "mph")] {
        s = s.replace(from, to);
    }
    for (from, to) in [("aaee", "ai"), ("aai", "ai"), ("ee", "i"), ("oo", "u"), ("aa", "a")] {
        s = s.replace(from, to);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::{pretty_latin, transliterate};

    #[test]
    fn pretty_names() {
        assert_eq!(pretty_latin("शहनाई"), "shahanai");
        assert_eq!(pretty_latin("shahnai"), "shahnai");
        assert_eq!(pretty_latin("सोना"), "sona");
        assert_eq!(pretty_latin("good"), "good");
        assert_eq!(pretty_latin("आंबे"), "ambe"); // fallback only; IndicXlit spells new names
    }

    #[test]
    fn transliterates_shop_words() {
        assert_eq!(transliterate("दो किलो चावल"), "do kilo chaaval");
        assert_eq!(transliterate("शर्मा जी"), "sharmaa jee");
        assert_eq!(transliterate("ज़्यादा"), "zyaadaa");
        assert_eq!(transliterate("200 का"), "200 kaa");
        assert_eq!(transliterate("cash"), "cash");
    }
}
