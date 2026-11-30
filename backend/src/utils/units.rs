//! Converting a spoken quantity into the unit an item is stocked / priced in.
//! Inside one measure: g ↔ kg, ml ↔ litre. Liquids said by weight ("1 kilo tel") count as litres
//! (shop usage: a "kilo" of oil is a 1-litre packet). Weight ↔ packet never converts here — a packet
//! item sold by weight is priced with its loose rate instead (see nlp::pricing).
use crate::domain::Unit;

/// A missing unit means "already in the stock unit". `None` when units don't convert (kg → pcs).
pub fn to_stock_unit(quantity: Option<f64>, unit: Option<Unit>, stock_unit: Unit) -> Option<f64> {
    let q = quantity?;
    let Some(u) = unit else { return Some(q) };
    if u == stock_unit {
        return Some(q);
    }
    match (u, stock_unit) {
        (Unit::G, Unit::Kg) | (Unit::Ml, Unit::L) => Some(q / 1000.0),
        (Unit::Kg, Unit::G) | (Unit::L, Unit::Ml) => Some(q * 1000.0),
        // dozen = 12 pieces (either way)
        (Unit::Pcs, Unit::Dozen) => Some(q / 12.0),
        (Unit::Dozen, Unit::Pcs) => Some(q * 12.0),
        // liquid said by weight: kilo = litre, gram = ml
        (Unit::Kg, Unit::L) | (Unit::G, Unit::Ml) => Some(q),
        (Unit::G, Unit::L) => Some(q / 1000.0),
        (Unit::Kg, Unit::Ml) => Some(q * 1000.0),
        _ => None,
    }
}
