//! Hindi / Hinglish / English number words. Recognisers usually give digits for big numbers, but small
//! ones and fractions ("do", "dhai sau", "saadhe teen") often arrive as words.
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::keywords::STOPWORDS;
use super::{key_set, KeySet};
use crate::nlp::normalizer::transliterate::transliterate;
use crate::nlp::resolver::phonetic::phonetic_key;

const NUMBER_WORDS: &[(f64, &[&str])] = &[
    (0.0, &["shunya", "zero", "शून्य"]),
    (1.0, &["ek", "one", "एक"]), (2.0, &["do", "two", "दो"]), (3.0, &["teen", "three", "तीन"]),
    (4.0, &["char", "chaar", "four", "चार"]), (5.0, &["paanch", "panch", "five", "पांच", "पाँच"]),
    (6.0, &["chhe", "chhah", "six", "छह", "छः", "छे"]), (7.0, &["saat", "seven", "सात"]),
    (8.0, &["aath", "eight", "आठ"]), (9.0, &["nau", "nine", "नौ"]), (10.0, &["das", "ten", "दस"]),
    (11.0, &["eleven"]), (12.0, &["twelve"]), (13.0, &["thirteen"]), (14.0, &["fourteen"]), (15.0, &["fifteen"]),
    (16.0, &["sixteen"]), (17.0, &["seventeen"]), (18.0, &["eighteen"]), (19.0, &["nineteen"]),
    (11.0, &["gyarah", "ग्यारह"]), (12.0, &["barah", "बारह"]), (13.0, &["terah", "तेरह"]), (14.0, &["chaudah", "चौदह"]),
    (15.0, &["pandrah", "पंद्रह"]), (16.0, &["solah", "सोलह"]), (17.0, &["satrah", "सत्रह"]), (18.0, &["atharah", "अठारह"]),
    (19.0, &["unnis", "उन्नीस"]), (20.0, &["bees", "twenty", "बीस"]), (25.0, &["pachchees", "pachchis", "पच्चीस"]),
    (30.0, &["tees", "thirty", "तीस"]), (35.0, &["paintees", "पैंतीस"]), (40.0, &["chalis", "chaalees", "forty", "चालीस"]),
    (45.0, &["paintalis", "पैंतालीस"]), (50.0, &["pachaas", "pachas", "fifty", "पचास"]),
    (60.0, &["saath", "sixty", "साठ"]), (70.0, &["sattar", "seventy", "सत्तर"]), (75.0, &["pachhattar", "पचहत्तर"]),
    (80.0, &["assi", "eighty", "अस्सी"]), (90.0, &["nabbe", "ninety", "नब्बे"]),
    // 21–99 (each has its own word in Hindi)
    (21.0, &["ikkis", "इक्कीस"]), (22.0, &["bais", "baais", "बाईस"]), (23.0, &["teis", "तेईस"]), (24.0, &["chaubis", "chaubees", "चौबीस"]),
    (26.0, &["chhabbis", "छब्बीस"]), (27.0, &["sattais", "सत्ताईस"]), (28.0, &["atthais", "अट्ठाईस"]), (29.0, &["untis", "उनतीस"]),
    (31.0, &["ikattis", "इकतीस"]), (32.0, &["battis", "बत्तीस"]), (33.0, &["taintis", "तैंतीस"]), (34.0, &["chauntis", "चौंतीस"]),
    (36.0, &["chhattis", "छत्तीस"]), (37.0, &["saintis", "सैंतीस"]), (38.0, &["adtis", "अड़तीस"]), (39.0, &["untalis", "उनतालीस"]),
    (41.0, &["iktalis", "इकतालीस"]), (42.0, &["bayalis", "बयालीस"]), (43.0, &["taintalis", "तैंतालीस"]), (44.0, &["chavalis", "चवालीस"]),
    (46.0, &["chhiyalis", "छियालीस"]), (47.0, &["saintalis", "सैंतालीस"]), (48.0, &["adtalis", "अड़तालीस"]), (49.0, &["unchas", "उनचास"]),
    (51.0, &["ikyavan", "इक्यावन"]), (52.0, &["bavan", "बावन"]), (53.0, &["tirpan", "तिरपन"]), (54.0, &["chauvan", "चौवन"]),
    (55.0, &["pachpan", "पचपन"]), (56.0, &["chhappan", "छप्पन"]), (57.0, &["sattavan", "सत्तावन"]), (58.0, &["atthavan", "अट्ठावन"]),
    (59.0, &["unsath", "उनसठ"]), (61.0, &["iksath", "इकसठ"]), (62.0, &["basath", "बासठ"]), (63.0, &["tirsath", "तिरसठ"]),
    (64.0, &["chaunsath", "चौंसठ"]), (65.0, &["painsath", "पैंसठ"]), (66.0, &["chhiyasath", "छियासठ"]), (67.0, &["sadsath", "सड़सठ"]),
    (68.0, &["adsath", "अड़सठ"]), (69.0, &["unhattar", "उनहत्तर"]), (71.0, &["ikhattar", "इकहत्तर"]), (72.0, &["bahattar", "बहत्तर"]),
    (73.0, &["tihattar", "तिहत्तर"]), (74.0, &["chauhattar", "चौहत्तर"]), (76.0, &["chhihattar", "छिहत्तर"]), (77.0, &["satattar", "सतहत्तर"]),
    (78.0, &["athattar", "अठहत्तर"]), (79.0, &["unasi", "उन्यासी"]), (81.0, &["ikyasi", "इक्यासी"]), (82.0, &["bayasi", "बयासी"]),
    (83.0, &["tirasi", "तिरासी"]), (84.0, &["chaurasi", "चौरासी"]), (85.0, &["pachasi", "पचासी"]), (86.0, &["chhiyasi", "छियासी"]),
    (87.0, &["sattasi", "सत्तासी"]), (88.0, &["athasi", "अट्ठासी"]), (89.0, &["navasi", "नवासी"]), (91.0, &["ikyanve", "इक्यानवे"]),
    (92.0, &["baanve", "बानवे"]), (93.0, &["tiranve", "तिरानवे"]), (94.0, &["chauranve", "चौरानवे"]), (95.0, &["pachanve", "पचानवे"]),
    (96.0, &["chhiyanve", "छियानवे"]), (97.0, &["sattanve", "सत्तानवे"]), (98.0, &["atthanve", "अट्ठानवे"]), (99.0, &["ninyanve", "निन्यानवे"]),
    (100.0, &["sau", "hundred", "सौ"]), (1000.0, &["hazaar", "hazar", "thousand", "हज़ार", "हजार"]),
    (100_000.0, &["lakh", "लाख"]),
];

/// Exact Latin spellings: always win.
pub static NUMBER_EXACT: LazyLock<HashMap<String, f64>> = LazyLock::new(|| {
    NUMBER_WORDS.iter().flat_map(|(n, ws)| ws.iter().map(move |w| (transliterate(w).to_lowercase(), *n))).collect()
});

/// Spellings matched exactly only: their sound key collides with common words ("chhe" ~ "chai").
const EXACT_ONLY: &[&str] = &["chhe", "chhah", "छह", "छः", "छे"];

/// Phonetic keys, only where unambiguous ("saat" 7 and "saath" 60 share a key, so it's dropped).
pub static NUMBER_BY_KEY: LazyLock<HashMap<String, f64>> = LazyLock::new(|| {
    let mut m: HashMap<String, f64> = HashMap::new();
    let mut clash: HashSet<String> = HashSet::new();
    for (n, ws) in NUMBER_WORDS {
        for w in ws.iter().filter(|w| !EXACT_ONLY.contains(w)) {
            let k = phonetic_key(w);
            match m.get(&k) {
                Some(v) if *v != *n => {
                    clash.insert(k);
                }
                _ => {
                    m.insert(k, *n);
                }
            }
        }
    }
    for k in clash {
        m.remove(&k);
    }
    m.retain(|k, _| !collides_with_common_word(k));
    m
});

/// A number word's sound key must not equal a function word or a "give" verb
/// ("dhai" ~ "de", "chhe" ~ "chai"); such words are then matched by exact spelling only.
fn collides_with_common_word(key: &str) -> bool {
    STOPWORDS.contains(key) || GIVE_VERBS.contains(key)
}

/// Key map plus exact Latin spellings, minus keys that collide with common words.
fn safe_map(groups: &[(f64, &[&str])]) -> HashMap<String, f64> {
    let mut m = HashMap::new();
    for (v, words) in groups {
        for w in *words {
            let k = phonetic_key(w);
            if !collides_with_common_word(&k) {
                m.insert(k, *v);
            }
            m.insert(format!("={}", transliterate(w).to_lowercase()), *v);
        }
    }
    m
}

/// Look up a fraction/modifier by exact spelling first, then by (safe) sound key.
pub fn lookup(map: &HashMap<String, f64>, latin: &str, key: &str) -> Option<f64> {
    map.get(&format!("={latin}")).or_else(|| map.get(key)).copied()
}

/// Words that are a value by themselves.
pub static FRACTIONS: LazyLock<HashMap<String, f64>> = LazyLock::new(|| {
    safe_map(&[
        (1.5, &["dedh", "derh", "डेढ़", "डेढ"][..]),
        (2.5, &["dhai", "dhaai", "ढाई"][..]),
        (0.5, &["aadha", "adha", "aadhi", "half", "आधा", "आधी"][..]),
    ])
});

/// Words that modify the next number: sawa teen = 3.25, saadhe teen = 3.5, paune teen = 2.75.
pub static MODIFIERS: LazyLock<HashMap<String, f64>> = LazyLock::new(|| {
    safe_map(&[
        (0.25, &["sawa", "savva", "सवा"][..]),
        // "saare"/"सारे" is how the recogniser often mishears साढ़े; only used right before a number.
        (0.5, &["saadhe", "sadhe", "साढ़े", "साढे", "saare", "sare", "सारे"][..]),
        (-0.25, &["paune", "पौने"][..]),
    ])
});

/// After these verbs "do" means "give" ("bhej do", "likh do"), not the number two.
pub static GIVE_VERBS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&[
        "bhej", "de", "likh", "kar", "bata", "hata", "mita", "rakh", "dila", "chala", "bana", "jod", "bol", "suna",
        "भेज", "दे", "लिख", "कर", "बता", "हटा", "मिटा", "रख", "दिला", "चला", "बना", "जोड़", "बोल", "सुना",
    ])
});
