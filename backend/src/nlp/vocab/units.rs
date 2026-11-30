//! Unit words → normalised unit and a multiplier ("darjan" = 12 pcs, "paav" = 0.25 kg).
use std::collections::HashMap;
use std::sync::LazyLock;

use super::key_map;
use crate::domain::Unit;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitWord {
    pub unit: Unit,
    pub mult: f64,
}

const fn u(unit: Unit, mult: f64) -> UnitWord {
    UnitWord { unit, mult }
}

pub static UNIT_WORDS: LazyLock<HashMap<String, UnitWord>> = LazyLock::new(|| {
    key_map(&[
        (u(Unit::Kg, 1.0), &["kilo", "kilos", "kg", "kilogram", "kilograms", "kgs", "किलो", "किलोग्राम", "केजी", "किलोज़"][..]),
        (u(Unit::G, 1.0), &["gram", "gm", "g", "grams", "gms", "ग्राम", "ग्राम्स", "जीएम"][..]),
        (u(Unit::L, 1.0), &["litre", "litres", "liter", "liters", "ltr", "l", "लीटर", "लिटर", "लीटर्स"][..]),
        (u(Unit::Ml, 1.0), &["ml", "मिली", "एमएल"][..]),
        (u(Unit::Pack, 1.0), &["packet", "packets", "paket", "pack", "packs", "pkt", "bottle", "bottles", "boxes", "pouch", "pouches", "pudiya", "strip", "patta", "dibba", "box", "peti", "bori",
            "पैकेट", "पैकेट्स", "पैक", "पुड़िया", "स्ट्रिप", "पत्ता", "डिब्बा", "पेटी", "बोरी", "बॉक्स", "बोतल", "बॉटल", "पाउच"][..]),
        (u(Unit::Pcs, 1.0), &["piece", "pieces", "pcs", "pc", "nag", "पीस", "पीसेस", "नग"][..]),
        (u(Unit::Pcs, 12.0), &["darjan", "dozen", "dozens", "dazan", "दर्जन", "डज़न", "डजन", "डोज़न", "डोजन", "दजन"][..]),
        (u(Unit::Kg, 0.25), &["paav", "pav", "पाव"][..]),
    ])
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nlp::resolver::phonetic::phonetic_key;

    #[test]
    fn english_units_written_in_devanagari_are_units() {
        for (w, unit, mult) in [("डज़न", Unit::Pcs, 12.0), ("डजन", Unit::Pcs, 12.0), ("दर्जन", Unit::Pcs, 12.0), ("केजी", Unit::Kg, 1.0),
            ("बॉक्स", Unit::Pack, 1.0), ("पाउच", Unit::Pack, 1.0), ("पीस", Unit::Pcs, 1.0)] {
            let u = UNIT_WORDS.get(&phonetic_key(w)).unwrap_or_else(|| panic!("{w} is not a unit"));
            assert_eq!((u.unit, u.mult), (unit, mult), "{w}");
        }
    }
}

