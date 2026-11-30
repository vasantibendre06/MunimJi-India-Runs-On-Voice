//! English words and brands that phones write in Devanagari ("गुड डे" for "Good Day"). Letter-by-letter
//! transliteration gives "gud de"; matching by SOUND against this list gives back the English spelling.
//! Used only to NAME new items/brands nicely — never to decide what was said.
use std::collections::HashMap;
use std::sync::LazyLock;

use crate::nlp::normalizer::transliterate::{has_devanagari, transliterate};
use crate::nlp::resolver::phonetic::{english_sound_key, phonetic_key};

const WORDS: &[&str] = &[
    // brands
    "good", "day", "bourbon", "marie", "milano", "nutrichoice", "unibic", "treat", "jimjam", "krackjack", "monaco", "parle-g",
    "hello", "cheese", "crunch", "mad", "angles", "too", "yumm", "pringles", "doritos", "act", "popcorn", "sunfeast", "mom", "magic",
    "eclairs", "melody", "perk", "munch", "five", "star", "dairy", "silk", "bournville", "gems", "kinder", "joy", "ferrero",
    "nescafe", "bru", "lipton", "tetley", "wagh", "bakri", "society", "patanjali", "dabur", "himalaya", "boost", "pediasure",
    "kissan", "maggi", "knorr", "ching", "secret", "veeba", "funfoods", "mother", "dairy", "nandini", "gowardhan", "chitale", "parle", "britannia", "sunfeast", "hide", "seek", "dark", "fantasy", "tiger",
    "tata", "amul", "fortune", "saffola", "aashirvaad", "pillsbury", "everest", "catch", "haldiram", "lays", "kurkure", "bingo",
    "maggi", "yippee", "nestle", "cadbury", "dairy", "milk", "kitkat", "horlicks", "bournvita", "boost", "complan",
    "pepsi", "coca", "cola", "sprite", "fanta", "thums", "limca", "frooti", "maaza", "slice", "real", "tropicana",
    "lux", "lifebuoy", "dettol", "santoor", "cinthol", "dove", "pears", "medimix", "godrej", "colgate", "pepsodent", "sensodyne",
    "close", "surf", "excel", "ariel", "tide", "rin", "wheel", "vim", "harpic", "lizol", "colin", "odomos", "goodknight", "mortein",
    "clinic", "plus", "sunsilk", "head", "shoulders", "garnier", "ponds", "vaseline", "nivea", "boroplus", "brooke", "bond", "taj",
    "red", "label", "gold", "classic", "fresh", "natural", "super", "premium", "special", "extra", "mini", "jumbo", "family", "pack",
    // products & common words
    "hair", "color", "dye", "shampoo", "conditioner", "cream", "lotion", "powder", "oil", "soap", "paste", "brush",
    "tooth", "toothbrush", "toothpaste", "onion", "potato", "tomato", "lemon", "ginger", "garlic", "bread", "butter", "cheese",
    "chips", "cake", "cookies", "rusk", "toast", "juice", "coffee", "tea", "sugar", "salt", "rice", "flour", "noodles", "pasta",
    "sauce", "ketchup", "jam", "honey", "ghee", "masala", "candle", "match", "battery", "bulb", "tissue", "napkin", "pad",
    "cold", "drink", "water", "bottle", "soda", "chocolate", "biscuit", "detergent", "liquid", "bar", "gel", "spray", "refill",
];

/// Sound key → English word (keys that two words share are dropped: no guessing).
static BY_SOUND: LazyLock<HashMap<String, &'static str>> = LazyLock::new(|| {
    let mut m: HashMap<String, &'static str> = HashMap::new();
    let mut clash = Vec::new();
    for w in WORDS {
        for k in [english_sound_key(w), phonetic_key(w)] {
            match m.get(&k) {
                Some(prev) if prev != w => clash.push(k),
                _ => {
                    m.insert(k, w);
                }
            }
        }
    }
    for k in clash {
        m.remove(&k);
    }
    m
});

/// Consonant pattern: Hindi spelling changes the vowels of English words (कलर "kalar" = color,
/// बॉर्बन "borban" = bourbon, हेयर "heyar" = hair), the consonants stay.
fn skeleton(key: &str) -> String {
    key.chars().filter(|c| !matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'w' | 'h')).collect()
}

/// Skeleton → English word; only skeletons that exactly one word on the list has.
static BY_SKELETON: LazyLock<HashMap<String, &'static str>> = LazyLock::new(|| {
    let mut m: HashMap<String, &'static str> = HashMap::new();
    let mut clash = Vec::new();
    for w in WORDS {
        let k = skeleton(&english_sound_key(w));
        if k.is_empty() {
            continue;
        }
        match m.get(&k) {
            Some(prev) if prev != w => clash.push(k),
            _ => {
                m.insert(k, w);
            }
        }
    }
    for k in clash {
        m.remove(&k);
    }
    m
});

/// Without a plural ending: "kukij" (कुकीज़) and "kukies" (cookies) both → "kuki".
fn stem(key: &str) -> &str {
    let k = key.trim_end_matches(['s', 'j', 'z']);
    let k = k.trim_end_matches('e');
    if k.len() >= 3 { k } else { key }
}

static BY_STEM: LazyLock<HashMap<String, &'static str>> = LazyLock::new(|| {
    let mut m: HashMap<String, &'static str> = HashMap::new();
    let mut clash = Vec::new();
    for w in WORDS {
        let k = stem(&english_sound_key(w)).to_string();
        match m.get(&k) {
            Some(prev) if prev != w => clash.push(k),
            _ => {
                m.insert(k, w);
            }
        }
    }
    for k in clash {
        m.remove(&k);
    }
    m
});

/// "गुड" → "good", "डे" → "day", "हेयर" → "hair". `None` for words not on the list.
pub fn english_spelling(word: &str) -> Option<&'static str> {
    if !has_devanagari(word) {
        return None;
    }
    let key = phonetic_key(&transliterate(word).to_lowercase());
    // the consonant pattern only for words of 3+ letters ("डे" must match exactly)
    BY_SOUND.get(&key).copied().or_else(|| BY_STEM.get(stem(&key)).copied()).or_else(|| {
        let w = BY_SKELETON.get(&skeleton(&key)).copied().filter(|_| key.len() >= 3)?;
        // same consonants AND close in sound overall (मोहर "mohar" ≠ marie; हेयर "heyar" = hair)
        (crate::nlp::resolver::phonetic::key_similarity(&key, &english_sound_key(w)) >= 0.75).then_some(w)
    })
}

/// Is this (Roman) spelling one of the known English/brand words? Prefers e.g. "cookies" among
/// IndicXlit's candidates.
pub fn is_english_word(s: &str) -> bool {
    WORDS.contains(&s) || SPELLING_VARIANTS.contains(&s)
}

/// Accepted spellings that are kept out of the sound maps (they'd clash with their twin).
const SPELLING_VARIANTS: &[&str] = &["colour", "flavour", "cookie", "biscuits", "chocolates"];

/// The English/brand word a Roman spelling sounds like ("anion" → "onion"), if one is close.
/// Roman-to-Roman, so much safer than matching Devanagari directly.
pub fn sounds_like_english(latin: &str) -> Option<&'static str> {
    let k = phonetic_key(latin);
    let (best, score) = WORDS.iter().map(|w| (*w, crate::nlp::resolver::phonetic::key_similarity(&k, &english_sound_key(w)))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    (score >= 0.8 && k.len() >= 4).then_some(best)
}

/// How to WRITE a spoken word in an item name: its English spelling if it is an English word written
/// in Devanagari ("गुड" → "good"), else a readable transliteration ("शहनाई" → "shahnai").
pub fn display_word(orig: &str) -> String {
    english_spelling(orig).map(str::to_string).unwrap_or_else(|| crate::nlp::normalizer::transliterate::pretty_latin(orig))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brands_in_devanagari_come_back_in_english() {
        assert_eq!(english_spelling("गुड"), Some("good"));
        assert_eq!(english_spelling("डे"), Some("day"));
        assert_eq!(english_spelling("बॉर्बन"), Some("bourbon"));
        assert_eq!(english_spelling("केले"), None, "Hindi 'kele' is not cola");

        assert_eq!(english_spelling("शैम्पू"), Some("shampoo"));
        assert_eq!(english_spelling("शहनाई"), None, "Hindi words stay Hindi");
        assert_eq!(english_spelling("मोहर"), None, "not 'marie'");
        assert_eq!(english_spelling("कुकीज़"), Some("cookies"));
        assert_eq!(english_spelling("मिलानो"), Some("milano"));
        assert_eq!(english_spelling("good"), None, "already English");
        assert_eq!(sounds_like_english("anion"), Some("onion"));
        assert_eq!(sounds_like_english("kele"), None);
        assert_eq!(sounds_like_english("aambe"), None);
    }
}
