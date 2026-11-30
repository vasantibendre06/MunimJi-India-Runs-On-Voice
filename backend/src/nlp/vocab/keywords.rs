//! Closed word classes used by slot extractors.
use std::collections::HashMap;
use std::sync::LazyLock;

use super::{key_map, key_set, KeySet};
use crate::utils::time::Period;

pub static UPI_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["upi", "online", "gpay", "phonepe", "paytm", "qr", "scan", "yupiai", "यूपीआई", "ऑनलाइन", "जीपे", "फोनपे", "पेटीएम"])
});

pub static CASH_WORDS: LazyLock<KeySet> =
    LazyLock::new(|| key_set(&["cash", "kaish", "nakad", "naqad", "nagad", "nakd", "कैश", "केश", "नकद", "नगद"]));

/// Marks a sale as on credit.
pub static UDHAAR_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["udhaar", "udhar", "udaar", "udhaari", "credit", "baaki", "baki", "bakaya", "khate", "khaate",
        "उधार", "उधारी", "बाकी", "बकाया", "क्रेडिट", "खाते"])
});

/// Next to a number, marks it as money.
pub static RUPEE_WORDS: LazyLock<KeySet> =
    LazyLock::new(|| key_set(&["rupaye", "rupay", "rupees", "rupee", "rs", "rupiya", "rupaiya", "रुपये", "रुपए", "रुपया", "रूपये"]));

/// Before a number, marks it as the bill amount: "total 240", "total amount 500", "कुल 300".
pub static TOTAL_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["total", "amount", "kul", "bill", "price", "daam", "dam", "टोटल", "अमाउंट", "कुल", "बिल", "दाम", "प्राइस"])
});

/// After a name these mark a person: "Ramesh ne 300 diye", "Ramesh ko udhaar", "Ramesh ke liye".
pub static PERSON_MARKERS_AFTER: LazyLock<KeySet> = LazyLock::new(|| key_set(&["ne", "ko", "ने", "को"]));
/// Before a name (English): "for Ramesh".
pub static PERSON_MARKERS_BEFORE: LazyLock<KeySet> = LazyLock::new(|| key_set(&["for", "give", "gave", "फॉर"]));

/// After a number, also marks it as money: "200 ka cheeni".
pub static OF_WORDS: LazyLock<KeySet> = LazyLock::new(|| key_set(&["ka", "ke", "ki", "का", "के", "की"]));

/// The word before these is a person's name: "Sharma ji", "Rekha didi".
pub static HONORIFICS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["ji", "jee", "bhaiya", "bhai", "didi", "aunty", "uncle", "sahab", "saab", "seth", "madam",
        "जी", "भैया", "भाई", "दीदी", "आंटी", "अंकल", "साहब", "साब", "सेठ", "मैडम"])
});

pub static PERIOD_WORDS: LazyLock<HashMap<String, Period>> = LazyLock::new(|| {
    key_map(&[
        (Period::Today, &["aaj", "today", "आज"][..]),
        (Period::Week, &["hafte", "hafta", "week", "saptah", "हफ्ते", "हफ़्ते", "हफ्ता", "सप्ताह", "वीक"][..]),
        (Period::Month, &["mahine", "mahina", "month", "महीने", "महीना", "मंथ"][..]),
    ])
});

/// 0 = Sunday … 6 = Saturday.
pub static WEEKDAYS: LazyLock<HashMap<String, u32>> = LazyLock::new(|| {
    key_map(&[
        (0, &["ravivaar", "ravivar", "itvaar", "itwar", "sunday", "रविवार", "इतवार", "संडे"][..]),
        (1, &["somvaar", "somvar", "monday", "सोमवार", "मंडे"][..]),
        (2, &["mangalvaar", "mangalvar", "tuesday", "मंगलवार"][..]),
        (3, &["budhvaar", "budhvar", "wednesday", "बुधवार"][..]),
        (4, &["guruvaar", "guruvar", "veervaar", "brihaspativaar", "thursday", "गुरुवार", "वीरवार", "बृहस्पतिवार"][..]),
        (5, &["shukravaar", "shukravar", "friday", "शुक्रवार"][..]),
        (6, &["shanivaar", "shanivar", "saturday", "शनिवार"][..]),
    ])
});

pub const WEEKDAY_NAMES: [(&str, &str); 7] = [
    ("Ravivaar", "रविवार"), ("Somvaar", "सोमवार"), ("Mangalvaar", "मंगलवार"), ("Budhvaar", "बुधवार"),
    ("Guruvaar", "गुरुवार"), ("Shukravaar", "शुक्रवार"), ("Shanivaar", "शनिवार"),
];

/// Days from today.
pub static RELATIVE_DAYS: LazyLock<HashMap<String, i64>> = LazyLock::new(|| {
    key_map(&[(0, &["aaj", "today", "आज"][..]), (1, &["kal", "tomorrow", "कल"][..]), (2, &["parso", "parson", "परसों", "परसो"][..])])
});
pub static NEXT_WORDS: LazyLock<KeySet> = LazyLock::new(|| key_set(&["agle", "agla", "next", "अगले", "अगला"]));
pub static DAY_WORDS: LazyLock<KeySet> = LazyLock::new(|| key_set(&["din", "day", "days", "दिन"]));
pub static AFTER_WORDS: LazyLock<KeySet> = LazyLock::new(|| key_set(&["baad", "बाद"]));
pub static DATE_WORDS: LazyLock<KeySet> = LazyLock::new(|| key_set(&["tarikh", "taarikh", "tareekh", "तारीख", "तारीख़"]));

/// Replies to "Sahi hai?" / "Message bhejun?".
pub static YES_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["haan", "ha", "haa", "han", "haanji", "yes", "sahi", "theek", "thik", "ok", "okay", "bilkul", "bhej", "bhejo", "send", "likho",
        "correct", "right", "done", "perfect",
        "हाँ", "हां", "हा", "हाँजी", "सही", "ठीक", "ओके", "बिलकुल", "भेज", "भेजो", "लिखो", "करेक्ट", "राइट", "डन", "यस"])
});
pub static NO_WORDS: LazyLock<KeySet> =
    LazyLock::new(|| key_set(&["nahi", "nahin", "na", "galat", "mat", "no", "not", "wrong", "incorrect",
        "नहीं", "नही", "ना", "गलत", "ग़लत", "मत", "नो", "नॉट", "रॉन्ग", "इनकरेक्ट"]));

/// Function words: never items, names or notes.
pub static STOPWORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&[
        "aur", "ka", "ke", "ki", "ko", "ne", "se", "me", "mein", "hai", "hain", "tha", "thi", "the", "toh", "to", "bhi", "h",
        "likh", "likho", "lo", "le", "khata", "khaata", "de", "dena", "diya", "diye", "di", "wala", "wale", "wali", "liya", "kar",
        "karo", "karna", "please", "plz", "saaman", "saman", "samaan", "kuch", "sab", "ye", "yeh", "wo", "woh", "is", "us", "mera",
        "meri", "mere", "apna", "ho", "hua", "hue", "gaya", "gayi", "gaye", "raha", "rahi", "bhar", "liye", "jab", "tab", "agar",
        "par", "pe", "ab", "abhi", "aa", "entry", "mal", "maal", "aaya", "aaye", "aayi", "bika", "bike", "becha", "dilana", "yaad",
        "bata", "batana", "kitna", "kitne", "kitni", "kya", "kaun", "sabse", "zyada", "jyada", "kam", "hone", "pura", "nahi",
        // fillers at the start of a sentence, and the word "stock" itself
        "arre", "are", "suno", "acha", "accha", "achha", "dekho", "stock", "stok",
        // English function words in Hinglish speech (never items or names)
        "and", "for", "of", "the", "to", "by", "on", "with", "from", "in", "at", "a", "an", "is", "was", "are",
        "paid", "pay", "payment", "give", "gave", "given", "take", "took", "sold", "sell", "buy", "bought",
        "total", "amount", "price", "bill", "kul", "only", "each", "per", "item", "items", "customer", "money",
        "supplier", "grahak", "wholesaler", "कस्टमर", "ग्राहक", "सप्लायर",
        "liye", "naam", "wala", "rate", "bhav", "bhaav", "daam", "naya", "nayi", "se",
        // everyday words (pronouns, verbs, question words, commands) — never items or names
        "tum", "tu", "aap", "main", "mai", "hum", "mujhe", "tumhe", "aapko", "unko", "inko", "koi", "kuchh", "sirf", "bhi",
        "karo", "kariye", "karna", "kar", "kardo", "kijiye", "jodo", "jod", "lagao", "lagaiye", "batao", "bataiye", "dekho", "dekhiye",
        "chahiye", "lena", "lo", "dedo", "dijiye", "rakho", "rakh", "likho", "likhiye", "suniye", "bolo", "boliye", "hatao", "nikalo",
        "calculate", "count", "add", "plus", "jama", "hisaab", "hisab", "please", "thank", "thanks", "okay", "acha", "theek", "bas",
        "kitna", "kitne", "kaise", "kyun", "kahan", "kab", "abhi", "phir", "fir", "aur", "ya", "lekin", "matlab", "yaar", "ji",
        "और", "का", "के", "की", "को", "ने", "से", "में", "है", "हैं", "था", "थी", "थे", "तो", "भी", "लिख", "लो", "ले", "खाता", "दे",
        "देना", "दिया", "दिए", "दी", "वाला", "वाले", "वाली", "लिया", "कर", "करो", "सामान", "कुछ", "सब", "ये", "यह", "वो", "वह", "इस",
        "उस", "मेरा", "हो", "हुआ", "गया", "गई", "रहा", "लिए", "जब", "अगर", "पर", "अब", "अभी", "एंट्री", "माल", "आया", "आए", "आई",
        "बिका", "याद", "बता", "कितना", "कितने", "कितनी", "क्या", "कौन", "सबसे", "ज़्यादा", "ज्यादा", "कम", "होने", "पूरा", "नहीं",
        "अरे", "सुनो", "अच्छा", "देखो", "स्टॉक",
        "एंड", "फॉर", "द", "बाय", "पेड", "पेमेंट", "टोटल", "अमाउंट", "कुल", "बिल", "प्राइस", "दाम", "ओनली", "लिए", "रेट", "भाव", "नया", "नई",
        "तुम", "तू", "आप", "मैं", "हम", "मुझे", "तुम्हें", "आपको", "कोई", "सिर्फ़", "सिर्फ", "करो", "कीजिए", "करना", "जोड़ो", "जोड़", "लगाओ",
        "बताओ", "देखो", "चाहिए", "लेना", "दे दो", "रखो", "लिखो", "बोलो", "हटाओ", "निकालो", "कैलकुलेट", "हिसाब", "प्लीज़", "बस", "कैसे", "क्यों",
        "कहाँ", "कब", "फिर", "या", "लेकिन", "मतलब", "यार",
    ])
});

/// "<supplier> se …" in restocks ("Agarwal Traders se 20 litre tel aaya").
pub static FROM_WORDS: LazyLock<KeySet> = LazyLock::new(|| key_set(&["se", "से"]));

/// "Work out the total yourself": bill = Σ quantity × rate.
pub static CALCULATE_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["calculate", "jodo", "jod", "lagao", "hisaab", "hisab", "count", "कैलकुलेट", "जोड़ो", "जोड़", "लगाओ", "हिसाब"])
});

/// Remove a line from the cart: "tel hata do", "shahanai nikaal do", "remove maggi".
pub static REMOVE_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["hata", "hatao", "hatado", "nikal", "nikaal", "nikalo", "remove", "delete", "mat", "kaat", "kaato",
        "हटा", "हटाओ", "हटा दो", "निकाल", "निकालो", "रिमूव", "मत", "काट", "काटो"])
});

/// Around a number, these make it a per-unit rate: "110 ke bhav", "rate 110", "110 wala", "per kilo".
pub static RATE_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["bhav", "bhaav", "rate", "daam", "wala", "wale", "wali", "भाव", "रेट", "दाम", "वाला", "वाले", "वाली"])
});
/// Between a price and a unit: "110 per kilo", "110 ka kilo", "110 prati kilo".
pub static PER_WORDS: LazyLock<KeySet> = LazyLock::new(|| key_set(&["per", "prati", "ka", "ke", "ki", "पर", "प्रति", "का", "के", "की"]));

/// Words that a restock sentence normally has. "Maal aaya" predicted without any → ask.
pub static RESTOCK_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["aaya", "aaye", "aayi", "aagaya", "mangaya", "mangwaya", "mangvaya", "kharida", "kharide", "delivery", "supplier",
        "wholesale", "godown", "maal", "stock", "bheja", "bheje", "purchase", "bought", "received", "arrived",
        "आया", "आए", "आये", "आई", "मंगाया", "मंगवाया", "खरीदा", "ख़रीदा", "डिलीवरी", "सप्लायर", "होलसेल", "माल", "भेजा"])
});
/// Words that a payback sentence normally has. "Udhaar wapas mila" predicted without any → ask.
pub static PAYBACK_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["jama", "lautaye", "lautaya", "wapas", "vapas", "chukaya", "chukaye", "mile", "mila", "pay", "paid", "return", "returned",
        "repay", "settle", "जमा", "लौटाए", "वापस", "चुकाया", "चुकाए", "मिले", "मिला", "रिटर्न"])
});
/// "Mohan ke naam 500 udhaar": "naam" after a name marks the person.
pub static NAME_WORDS: LazyLock<KeySet> = LazyLock::new(|| key_set(&["naam", "naame", "account", "khata", "khate", "khaate", "नाम", "खाता", "खाते"]));
/// "Gave" verbs: payback only with "ne" ("Sharma ji ne 300 diye"); with "ko" it's giving goods on credit.
pub static GAVE_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["diye", "diya", "de", "dediye", "bheje", "kiye", "kie", "karaye", "दिए", "दिये", "दिया", "दे", "भेजे", "किए", "किये", "करवाए"])
});
/// Goods arriving from a supplier: a sale or stock count with these words is likely a restock.
pub static ARRIVAL_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["aaya", "aaye", "aayi", "aagaya", "mangaya", "mangwaya", "mangvaya", "bheja", "supplier", "wholesale", "received", "arrived",
        "आया", "आए", "आये", "आई", "मंगाया", "मंगवाया", "भेजा", "सप्लायर", "होलसेल"])
});

/// Words of a shop expense: if one is said, a quantity ("20 litre petrol") doesn't make it a sale.
pub static EXPENSE_WORDS: LazyLock<KeySet> = LazyLock::new(|| {
    key_set(&["kharcha", "kharch", "bill", "bijli", "kiraya", "rent", "salary", "tankhwah", "petrol", "diesel", "transport", "bhada",
        "mazdoor", "dihadi", "chai", "pani", "recharge", "expense", "electricity",
        "खर्चा", "खर्च", "बिल", "बिजली", "किराया", "सैलरी", "तनख्वाह", "पेट्रोल", "डीज़ल", "भाड़ा", "मज़दूर", "रिचार्ज"])
});

/// Words that by themselves say "expense".
pub static EXPENSE_STRONG: LazyLock<KeySet> = LazyLock::new(|| key_set(&["kharcha", "kharch", "expense", "खर्चा", "खर्च"]));
