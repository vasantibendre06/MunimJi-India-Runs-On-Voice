//! A typical kirana shelf. Chawal has two types (basmati, tukda) to demo "Kaunsa chawal?".
//! Tel starts low so the "khatam hoga" warning can be demoed.
use crate::domain::{StockItem, Unit};

pub struct SeedItem {
    pub item: &'static str,
    pub name_hi: &'static str,
    pub aliases: &'static [&'static str],
    pub unit: Unit,
    /// Selling rate per unit (seeded as the owner's last confirmed rate).
    pub price: f64,
    pub stock: f64,
    /// Usual quantity per sale; only used to generate history.
    pub sale_range: (f64, f64),
    /// (family, family in Hindi, family words, short type label) for products with types.
    pub family: Option<(&'static str, &'static str, &'static [&'static str], &'static str)>,
}

const CHAWAL: (&str, &str, &[&str], &str) = ("chawal", "चावल", &["chaawal", "chaval", "rice", "चावल"], "");

const fn item(item: &'static str, name_hi: &'static str, aliases: &'static [&'static str], unit: Unit, price: f64, stock: f64, sale_range: (f64, f64)) -> SeedItem {
    SeedItem { item, name_hi, aliases, unit, price, stock, sale_range, family: None }
}

pub const SEED_ITEMS: &[SeedItem] = &[
    SeedItem {
        family: Some((CHAWAL.0, CHAWAL.1, CHAWAL.2, "Basmati")),
        ..item("basmati chawal", "बासमती चावल", &["basmati", "basmati rice", "बासमती"], Unit::Kg, 100.0, 30.0, (1.0, 5.0))
    },
    SeedItem {
        family: Some((CHAWAL.0, CHAWAL.1, CHAWAL.2, "Tukda")),
        ..item("tukda chawal", "टुकड़ा चावल", &["tukda", "tukde", "tukra", "toota", "tuta", "broken rice", "टुकड़ा", "टुकड़े", "टूटा"], Unit::Kg, 50.0, 25.0, (1.0, 5.0))
    },
    item("tel", "तेल", &["tael", "oil", "sarson", "refined"], Unit::L, 160.0, 7.0, (0.5, 1.5)),
    item("cheeni", "चीनी", &["chini", "shakkar", "sugar"], Unit::Kg, 45.0, 18.0, (1.0, 2.0)),
    item("aata", "आटा", &["atta", "ata", "gehun", "flour"], Unit::Kg, 40.0, 35.0, (2.0, 10.0)),
    item("daal", "दाल", &["dal", "dhal", "arhar", "toor", "moong"], Unit::Kg, 120.0, 15.0, (0.5, 2.0)),
    item("namak", "नमक", &["salt"], Unit::Pack, 25.0, 30.0, (1.0, 2.0)),
    item("chai patti", "चाय पत्ती", &["chai", "chaipatti", "patti", "tea"], Unit::Pack, 110.0, 20.0, (1.0, 2.0)),
    item("doodh", "दूध", &["dudh", "milk"], Unit::L, 60.0, 25.0, (1.0, 3.0)),
    item("sabun", "साबुन", &["saboon", "soap"], Unit::Pcs, 35.0, 40.0, (1.0, 3.0)),
    item("biscuit", "बिस्कुट", &["biskut", "biscuits", "parle"], Unit::Pack, 10.0, 80.0, (1.0, 6.0)),
    item("maggi", "मैगी", &["magi", "noodles"], Unit::Pack, 14.0, 60.0, (1.0, 4.0)),
    item("anda", "अंडा", &["ande", "egg", "eggs"], Unit::Pcs, 7.0, 90.0, (6.0, 12.0)),
    item("paracetamol", "पैरासिटामोल", &["crocin", "dolo"], Unit::Pack, 30.0, 25.0, (1.0, 2.0)),
];

impl SeedItem {
    /// As a catalogue record. `rate_on`: day the seeded rate counts as set (yesterday → today's
    /// rate card asks the owner to confirm).
    pub fn to_stock_item(&self, rate_on: Option<String>) -> StockItem {
        let mut s = StockItem::new(self.item, self.unit);
        s.name_hi = Some(self.name_hi.into());
        s.aliases = self.aliases.iter().map(|a| (*a).into()).collect();
        s.quantity = self.stock;
        s.usual_price = Some(self.price);
        s.rate = Some(self.price);
        s.rate_on = rate_on;
        if let Some((family, family_hi, family_aliases, variant)) = self.family {
            s.family = Some(family.into());
            s.family_hi = Some(family_hi.into());
            s.family_aliases = family_aliases.iter().map(|a| (*a).into()).collect();
            s.variant = Some(variant.into());
        }
        s
    }
}
