//! Which rate and unit a cart line is priced in. One place, used on every parse and every change.
//!
//!   weight item (₹/kg)   said in g/kg/paav       → converts (40 g = 0.04 kg)
//!   liquid item (₹/litre) said in ml/litre        → converts
//!   liquid item          said in g/kg ("1 kilo tel") → kilo counts as litre (shown as litre)
//!   packet item (₹/packet) said in g/kg or ml/l  → sold LOOSE: priced with its loose ₹/kg (or ₹/litre);
//!                                                    unknown loose rate → asked once ("namak khula kitne ka kilo?")
//!   count item (₹/piece)  said in dozen           → 12 pieces (vocab)
use crate::domain::{Measure, Unit};
use crate::nlp::types::ItemMatch;

/// The unit a NEW item is priced per: shops quote ₹/kilo and ₹/litre, so "10 gram daalchini" is
/// priced per kilo (10 g × ₹800/kg = ₹8), not per gram.
pub fn price_unit_for(said: Option<Unit>) -> Option<Unit> {
    said.map(Unit::base)
}

/// The same for a cart line: a quantity said in dozens is priced per dozen ("12 dozen aam").
pub fn price_unit_for_line(it: &ItemMatch) -> Option<Unit> {
    if it.dozen { Some(Unit::Dozen) } else { price_unit_for(it.unit) }
}

/// Settle each line's unit and rate basis. Idempotent; a rate the owner just told is never replaced.
pub fn normalize_units(items: &mut [ItemMatch]) {
    for it in items.iter_mut() {
        if !it.known && it.stock_unit.is_none() {
            it.stock_unit = price_unit_for_line(it); // new item: ₹ per kilo / litre / packet / piece / dozen
        }
        // "6 aam" of an item priced per dozen: a bare count is pieces (½ dozen), not 6 dozen.
        if it.unit.is_none() && it.stock_unit == Some(Unit::Dozen) && it.quantity.is_some() && !it.dozen {
            it.unit = Some(Unit::Pcs);
        }
        let (Some(said), Some(stock)) = (it.unit, it.stock_unit) else { continue };
        match (stock.measure(), said.measure()) {
            // "1 kilo tel" → 1 litre: show it the way the item is sold.
            (Measure::Volume, Measure::Weight) => it.unit = Some(if said == Unit::Kg { Unit::L } else { Unit::Ml }),
            // A packet/piece item asked for by weight or volume → the loose price.
            (Measure::Pack | Measure::Count, Measure::Weight | Measure::Volume) if !it.loose => {
                it.loose = true;
                let base = said.base();
                it.stock_unit = Some(base);
                if !it.rate_is_new {
                    it.rate = it.loose_rate.filter(|_| it.loose_unit.is_none_or(|u| u == base));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(stock: Unit, said: Unit, rate: f64, loose_rate: Option<f64>) -> ItemMatch {
        serde_json::from_value(serde_json::json!({
            "name": "x", "nameHi": null, "spoken": "x", "quantity": 1.0, "unit": said, "known": true, "score": 1.0,
            "start": 0, "end": 0, "stockUnit": stock, "usualPrice": null, "rate": rate, "looseRate": loose_rate, "looseUnit": loose_rate.map(|_| Unit::Kg)
        }))
        .expect("item json")
    }

    #[test]
    fn packet_item_by_weight_uses_loose_rate_or_asks() {
        let mut items = vec![line(Unit::Pack, Unit::G, 25.0, Some(20.0)), line(Unit::Pack, Unit::Kg, 25.0, None)];
        normalize_units(&mut items);
        assert!(items[0].loose && items[0].rate == Some(20.0) && items[0].stock_unit == Some(Unit::Kg));
        assert!(items[1].loose && items[1].rate.is_none(), "unknown loose rate → asked");
    }

    #[test]
    fn liquid_by_weight_is_litre_and_same_measure_untouched() {
        let mut items = vec![line(Unit::L, Unit::Kg, 160.0, None), line(Unit::Kg, Unit::G, 45.0, None)];
        normalize_units(&mut items);
        assert_eq!((items[0].unit, items[0].rate, items[0].loose), (Some(Unit::L), Some(160.0), false));
        assert_eq!((items[1].unit, items[1].rate, items[1].loose), (Some(Unit::G), Some(45.0), false));
    }
}
