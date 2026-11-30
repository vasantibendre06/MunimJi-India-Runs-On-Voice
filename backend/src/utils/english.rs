//! English names for common shop words, for the English app language ("cheeni" → sugar).
//! Names not listed (brands, new items, people) stay as they are.
const WORDS: &[(&str, &str)] = &[
    ("cheeni", "sugar"), ("chini", "sugar"), ("chawal", "rice"), ("tukda", "broken"), ("tel", "oil"), ("aata", "wheat flour"),
    ("atta", "wheat flour"), ("daal", "dal"), ("dal", "dal"), ("namak", "salt"), ("doodh", "milk"), ("anda", "eggs"),
    ("ande", "eggs"), ("sabun", "soap"), ("chai", "tea"), ("patti", "leaves"), ("pyaaz", "onion"), ("pyaz", "onion"),
    ("aloo", "potato"), ("aaloo", "potato"), ("tamatar", "tomato"), ("kela", "banana"), ("kele", "bananas"), ("aam", "mango"),
    ("seb", "apple"), ("dalchini", "cinnamon"), ("daalchini", "cinnamon"), ("ilayachi", "cardamom"), ("elaichi", "cardamom"),
    ("laung", "clove"), ("jeera", "cumin"), ("haldi", "turmeric"), ("mirch", "chilli"), ("dhaniya", "coriander"),
    ("besan", "gram flour"), ("suji", "semolina"), ("sooji", "semolina"), ("maida", "refined flour"), ("dahi", "curd"),
    ("paneer", "paneer"), ("ghee", "ghee"), ("makhan", "butter"), ("mithai", "sweets"), ("machis", "matchbox"),
    ("agarbatti", "incense sticks"), ("kala", "black"), ("gud", "jaggery"), ("shakkar", "sugar"), ("sarson", "mustard"),
    ("moong", "moong"), ("arhar", "toor"), ("chana", "chickpeas"), ("rajma", "kidney beans"), ("poha", "poha"),
];

/// "cheeni" → "sugar", "basmati chawal" → "basmati rice", "kala namak" → "black salt".
pub fn item_en(name: &str) -> String {
    name.split_whitespace()
        .map(|w| WORDS.iter().find(|(h, _)| *h == w.to_lowercase()).map(|(_, e)| (*e).to_string()).unwrap_or_else(|| w.to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert_eq!(super::item_en("basmati chawal"), "basmati rice");
        assert_eq!(super::item_en("kala namak"), "black salt");
        assert_eq!(super::item_en("good day biscuit"), "good day biscuit");
    }
}
