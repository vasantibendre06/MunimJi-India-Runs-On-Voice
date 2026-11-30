//! Filling and correcting a draft without re-guessing its intent:
//! answers ("300", "cash", "Shanivaar"), corrections ("Nahi, 3 kilo", "nahi, Verma ji ka"),
//! and tapped choice buttons ("Sharma ji" / "cheeni").
use super::extract::extract;
use super::pipeline::finalize;
use super::types::{Awaiting, Choice, CustomerMatch, Draft, ItemMatch, ParseContext};
use crate::domain::{Spoken, StockItem};
use crate::validation::parsed::{CustomerRef, Intent};

fn set_customer(d: &mut Draft, c: CustomerMatch) {
    d.parsed.customer = Some(CustomerRef { id: c.id.clone(), name_spoken: Some(c.name_spoken.clone()) });
    if let Some(r) = d.parsed.reminder.as_mut().filter(|r| r.item.is_none()) {
        r.customer_id = c.id.clone();
    }
    d.customer = Some(c);
}

/// Apply a spoken follow-up. The intent stays; only fields change.
pub fn apply_followup(draft: &Draft, text: &str, ctx: &ParseContext<'_>) -> Draft {
    let mut d = draft.clone();
    let allow_new = matches!(d.parsed.intent, Intent::LogSale | Intent::LogUdhaar | Intent::LogRestock | Intent::SetStock);
    let ex = extract(text, ctx, allow_new);
    let awaiting = d.awaiting;
    if awaiting == Some(Awaiting::Discount) {
        return answer_discount(d, text, &ex, ctx);
    }
    let upi_locked = d.pending_payment.is_some(); // the bank's amount can't be changed by voice

    // ---- "tel hata do": remove the named items from the cart
    if ex.remove {
        let names: Vec<String> = ex.items.items.iter().map(|i| i.name.clone()).collect();
        let before = d.items.len();
        d.items.retain(|it| !names.iter().any(|n| *n == it.name || it.name.ends_with(&format!(" {n}")) || n.ends_with(&format!(" {}", it.name))));
        if d.items.len() != before {
            d.spoken_amount = None; // the old total no longer applies
            d.amount_chosen = false;
            if d.pending_payment.is_none() {
                d.parsed.amount = None;
            }
            return refinalize(d, ctx);
        }
    }
    // ---- a spoken rate ("basmati 110 ke bhav", "110 rupaye kilo") updates that line's rate
    if !ex.numbers.rates.is_empty() && !d.items.is_empty() && !suggestion_pending(&d) {
        let named: Vec<String> = ex.items.items.iter().map(|i| i.name.clone()).collect();
        for r in &ex.numbers.rates {
            let asked = (awaiting == Some(Awaiting::Rate)).then(|| d.items.iter().position(rate_asked)).flatten();
            let idx = asked
                .or_else(|| d.items.iter().position(|it| named.contains(&it.name)))
                .or_else(|| d.items.iter().position(|it| it.rate.is_none()))
                .unwrap_or(d.items.len() - 1);
            let it = &mut d.items[idx];
            it.rate = Some(r.value);
            it.rate_is_new = true;
            if it.stock_unit.is_none() {
                it.stock_unit = crate::nlp::pricing::price_unit_for_line(it);
            }
        }
        return refinalize(d, ctx);
    }
    // (4) "Ye 'cheeni' tha?" / "Bikri likhun ya Kharcha?" are choice questions: a number or a price is
    //     NOT the bill total — leave the draft as it is and ask again (a button or "haan"/"nahi" answers it).
    if suggestion_pending(&d) && super::extract::classify_reply(text) == super::extract::Reply::Other && ex.items.items.is_empty() {
        return draft.clone();
    }
    // ---- "calculate karo / jod do": bill = Σ quantity × rate
    if ex.calculate && d.pending_payment.is_none() {
        d.parsed.amount = None;
        d.spoken_amount = None;
        d.amount_chosen = true;
    }

    // ---- answers to the type / rate / amount questions
    let number = ex.amount().or_else(|| ex.items.loose_quantities.first().map(|q| q.value));
    match awaiting {
        Some(Awaiting::Rate) => {
            if let (Some(v), Some(slot)) = (number, d.items.iter_mut().find(|i| rate_asked(i))) {
                slot.rate = Some(v);
                slot.rate_is_new = true;
                if slot.stock_unit.is_none() {
                    slot.stock_unit = crate::nlp::pricing::price_unit_for_line(slot);
                }
                return refinalize(d, ctx);
            }
        }
        Some(Awaiting::Variant) => {
            let said = ex.items.items.iter().find(|i| i.known).map(|i| i.name.clone());
            let pick = said.or_else(|| {
                (super::extract::classify_reply(text) == super::extract::Reply::Yes)
                    .then(|| draft.choices.first().and_then(|c| match c { Choice::Variant { item, .. } => Some(item.clone()), _ => None }))
                    .flatten()
            });
            if let Some(item) = pick
                && let Some(stock) = ctx.items.iter().find(|s| s.item == item)
                && let Some(slot) = d.items.iter_mut().find(|i| !i.variants.is_empty())
            {
                set_type(slot, stock);
                return refinalize(d, ctx);
            }
            // Any other type name ("shahnai") → a new type of this family; its rate is asked next.
            let word = ex.tokens.iter().find(|t| {
                !t.used && t.latin.len() >= 3 && !crate::nlp::vocab::keywords::STOPWORDS.contains(&t.key) && !t.latin.starts_with(|c: char| c.is_ascii_digit())
            });
            if let (Some(w), Some(slot)) = (word, d.items.iter_mut().find(|i| !i.variants.is_empty())) {
                let family = slot.name.clone();
                slot.name_hi = crate::nlp::normalizer::transliterate::has_devanagari(&w.orig).then(|| format!("{} {}", w.orig, slot.name_hi.clone().unwrap_or_else(|| family.clone())));
                slot.name = format!("{} {family}", crate::nlp::normalizer::transliterate::pretty_latin(&w.orig));
                slot.new_type_of = Some(family);
                slot.variants.clear();
                slot.known = false;
                slot.rate = None;
                return refinalize(d, ctx);
            }
        }
        Some(Awaiting::Amount) if !upi_locked => {
            if let Some(v) = number {
                // Choosing between rate total and the spoken amount, or answering "Kitne rupaye?".
                let choosing = draft.choices.iter().any(|c| matches!(c, Choice::Amount { .. }));
                d.parsed.amount = Some(v);
                if choosing { d.amount_chosen = true } else { d.spoken_amount = Some(v) }
                return refinalize(d, ctx);
            }
        }
        _ => {}
    }

    // "haan" to "Ye 'cheeni' tha?" picks the first suggestion.
    if awaiting == Some(Awaiting::Item)
        && super::extract::classify_reply(text) == super::extract::Reply::Yes
        && let Some(first) = draft.choices.first().cloned()
    {
        return apply_choice(draft, &first, ctx);
    }

    if let Some(c) = ex.customer.clone().filter(|c| c.id.is_some() || c.is_new) {
        set_customer(&mut d, c);
    }
    if !upi_locked {
        if let Some(a) = ex.amount() {
            // An amount said in a correction ("nahi, 190") overrides the rate total (bill shows the discount).
            d.parsed.amount = Some(a);
            d.spoken_amount = Some(a);
            d.amount_chosen = true;
        } else if awaiting == Some(Awaiting::Amount)
            && let Some(q) = ex.items.loose_quantities.first().filter(|q| q.unit.is_none())
        {
            d.parsed.amount = Some(q.value); // a bare "300" after "Kitne rupaye?"
        }
        if ex.udhaar && d.parsed.intent == Intent::LogSale {
            d.parsed.intent = Intent::LogUdhaar;
            d.parsed.payment_method = None;
        } else if let Some(m) = ex.method {
            d.parsed.payment_method = Some(m);
            if d.parsed.intent == Intent::LogUdhaar {
                d.parsed.intent = Intent::LogSale;
            }
        }
    }
    if let (Some(date), Some(r)) = (&ex.date, d.parsed.reminder.as_mut()) {
        r.remind_on = Some(date.clone());
    }
    if let Some(s) = ex.supplier.clone() {
        d.parsed.supplier = Some(s);
    }

    // Items and quantities. "aur …" adds to the cart; otherwise it corrects ("nahi, 3 kilo").
    let adding = ex.tokens.iter().any(|t| ["aur", "and", "plus", "bhi", "और", "भी"].iter().any(|w| crate::nlp::resolver::phonetic::phonetic_key(w) == t.key));
    let new_items: Vec<_> = ex.items.items.iter().filter(|i| i.known || allow_new || !i.variants.is_empty() || i.new_type_of.is_some()).cloned().collect();
    if adding && !new_items.is_empty() {
        d.items.extend(new_items);
        return refinalize(d, ctx); // finalize merges same item + unit (1 kg + 1 kg → 2 kg)
    }
    for ni in &new_items {
        let family_slot = ctx.items.iter().find(|s| s.item == ni.name).and_then(|s| s.family.clone())
            .and_then(|f| d.items.iter().position(|x| x.name == f && !x.variants.is_empty()));
        if let Some(pos) = family_slot {
            let stock = ctx.items.iter().find(|s| s.item == ni.name).expect("checked above");
            set_type(&mut d.items[pos], stock);
            if ni.quantity.is_some() {
                d.items[pos].quantity = ni.quantity;
                d.items[pos].unit = ni.unit;
            }
        } else if let Some(same) = d.items.iter_mut().find(|x| x.name == ni.name) {
            if ni.quantity.is_some() {
                same.quantity = ni.quantity;
                same.unit = ni.unit;
            }
        } else if d.items.len() == 1 && new_items.len() == 1 && !ex.udhaar {
            // "Nahi, cheeni" — the single item was misheard; keep its quantity if none was said.
            let old = d.items[0].clone();
            let mut replaced = ni.clone();
            if replaced.quantity.is_none() {
                replaced.quantity = old.quantity;
                replaced.unit = old.unit;
            }
            d.items[0] = replaced;
        } else {
            d.items.push(ni.clone());
        }
    }
    if new_items.is_empty() && awaiting != Some(Awaiting::Amount)
        && let Some(q) = ex.items.loose_quantities.first().copied()
    {
        // "Nahi, 3 kilo" — apply to the item missing a quantity, else the one that has one, else the first.
        let idx = d
            .items
            .iter()
            .position(|x| x.quantity.is_none() && awaiting == Some(Awaiting::Quantity))
            .or_else(|| d.items.iter().position(|x| x.quantity.is_some()))
            .or(if d.items.is_empty() { None } else { Some(0) });
        if let Some(i) = idx {
            d.items[i].quantity = Some(q.value);
            d.items[i].unit = q.unit.or(d.items[i].unit);
            d.items[i].dozen = q.dozen;
        }
    }
    if let (Some(r), Some(first)) = (d.parsed.reminder.as_mut(), d.items.first())
        && r.item.is_some()
    {
        r.item = Some(first.name.clone());
    }

    d.choices.clear();
    d.question = None;
    finalize(&mut d, &ctx.today);
    d
}

/// Apply a tapped choice button.
pub fn apply_choice(draft: &Draft, choice: &Choice, ctx: &ParseContext<'_>) -> Draft {
    let mut d = draft.clone();
    match choice {
        Choice::Customer { id, .. } => {
            if let Some(c) = ctx.customers.iter().find(|c| &c.id == id) {
                let spoken = d.customer.as_ref().map(|m| m.name_spoken.clone()).unwrap_or_else(|| c.name.clone());
                set_customer(
                    &mut d,
                    CustomerMatch { id: Some(c.id.clone()), name_spoken: spoken, display: c.name.clone(), display_hi: c.name_hi.clone(), score: 1.0, ambiguous: vec![], maybe: None, is_new: false },
                );
            }
        }
        Choice::CustomerNew { name, .. } => set_customer(
            &mut d,
            CustomerMatch { id: None, name_spoken: name.clone(), display: name.clone(), display_hi: None, score: 1.0, ambiguous: vec![], maybe: None, is_new: true },
        ),
        Choice::Variant { for_spoken, item, .. } => {
            if let (Some(slot), Some(stock)) = (d.items.iter_mut().find(|x| &x.spoken == for_spoken && !x.variants.is_empty()), ctx.items.iter().find(|s| &s.item == item)) {
                set_type(slot, stock);
            }
        }
        // Re-reading with a chosen intent needs the model: handled by the HTTP layer (Parser::parse_as).
        Choice::Intent { .. } => {}
        Choice::Amount { value, .. } => {
            d.parsed.amount = Some(*value);
            d.amount_chosen = true;
            // Chose the rate total → keep it in step with the cart from now on.
            if d.rate_total.is_some_and(|t| (t - value).abs() < 0.5) {
                d.spoken_amount = None;
            }
        }
        Choice::Discount { value, .. } => {
            apply_discount(&mut d, *value, false);
            return refinalize(d, ctx);
        }
        Choice::Item { for_spoken, item, .. } | Choice::ItemNew { for_spoken, item, .. } => {
            if let Some(slot) = d.items.iter_mut().find(|x| &x.spoken == for_spoken) {
                slot.suggestions.clear();
                match ctx.items.iter().find(|s| &s.item == item) {
                    Some(stock) => {
                        slot.name = stock.item.clone();
                        slot.name_hi = stock.name_hi.clone();
                        slot.known = true;
                        slot.score = 1.0;
                        slot.stock_unit = Some(stock.unit);
                        slot.usual_price = stock.usual_price;
                        slot.rate = stock.rate;
                        slot.rate_is_new = false;
                        slot.loose_rate = stock.loose_rate;
                        slot.loose_unit = stock.loose_unit;
                        slot.loose = false;
                    }
                    None => {
                        slot.name = item.clone();
                        slot.known = false;
                    }
                }
            }
        }
    }
    d.choices.clear();
    d.question = None;
    // A resolved clarification lifts the confidence penalty it caused.
    d.parsed.confidence = d.parsed.confidence.max(0.8);
    finalize(&mut d, &ctx.today);
    d
}

/// Turn a family placeholder ("chawal") into the chosen type ("basmati chawal"), keeping quantity.
fn set_type(slot: &mut ItemMatch, stock: &StockItem) {
    slot.name = stock.item.clone();
    slot.name_hi = stock.name_hi.clone();
    slot.known = true;
    slot.score = 1.0;
    slot.stock_unit = Some(stock.unit);
    slot.usual_price = stock.usual_price;
    slot.rate = stock.rate;
    slot.variants.clear();
}

fn refinalize(mut d: Draft, ctx: &ParseContext<'_>) -> Draft {
    d.choices.clear();
    d.question = None;
    finalize(&mut d, &ctx.today);
    d
}

/// Remove one cart line by its position (the ✕ button on the confirm card).
pub fn remove_item(draft: &Draft, index: usize, ctx: &ParseContext<'_>) -> Draft {
    let mut d = draft.clone();
    if index < d.items.len() {
        d.items.remove(index);
        d.spoken_amount = None;
        d.amount_chosen = false;
        if d.pending_payment.is_none() {
            d.parsed.amount = None; // recomputed from the remaining lines' rates
        }
    }
    refinalize(d, ctx)
}

/// The owner typed (or changed) a line's price on the confirm card: that rate is used for this bill
/// and saved as the item's current rate when the entry is confirmed. The total is recalculated.
pub fn set_line_rate(draft: &Draft, index: usize, rate: f64, ctx: &ParseContext<'_>) -> Draft {
    let mut d = draft.clone();
    if rate <= 0.0 {
        return d;
    }
    if let Some(it) = d.items.get_mut(index) {
        it.rate = Some(rate);
        it.rate_is_new = true;
        if it.stock_unit.is_none() {
            it.stock_unit = crate::nlp::pricing::price_unit_for_line(it);
        }
        d.amount_chosen = false; // a new price → the bill is Σ qty × rate again
        if matches!(d.awaiting, Some(Awaiting::Rate)) {
            d.awaiting = None;
            d.question = None;
        }
    }
    refinalize(d, ctx)
}

/// The line a rate question is about (same rule as `finalize`): the first unpriced line.
fn rate_asked(i: &ItemMatch) -> bool {
    i.rate.is_none() && (i.known || i.new_type_of.is_some() || i.quantity.is_some())
}

/// A choice question is open whose answer is never a price: "Ye 'cheeni' tha?" (item suggestion)
/// or "Bikri likhun ya Kharcha?" (intent). A number said then must not become the bill total.
fn suggestion_pending(d: &Draft) -> bool {
    d.awaiting == Some(Awaiting::Item)
        || d.choices.iter().any(|c| matches!(c, Choice::Item { .. } | Choice::ItemNew { .. } | Choice::Intent { .. }))
}

/// Before saving a sale: "Koi discount diya?" with a "Nahi" button. Asked once per entry.
pub fn ask_discount(draft: &Draft, ctx: &ParseContext<'_>) -> Draft {
    let mut d = refinalize(draft.clone(), ctx);
    let (q, choices) = super::questions::discount_question();
    d.question = Some(q);
    d.choices = choices;
    d.awaiting = Some(Awaiting::Discount);
    d.discount_asked = true;
    d
}

const PERCENT_WORDS: &[&str] = &["percent", "pratishat", "parsent", "pc", "प्रतिशत", "परसेंट", "पर्सेंट"];

/// "nahi" → no discount; "20" / "20 rupaye" → ₹20; "10 percent" / "10%" → 10% of the subtotal;
/// "haan" alone → "Kitna discount?".
fn answer_discount(mut d: Draft, text: &str, _ex: &super::extract::Extracted, ctx: &ParseContext<'_>) -> Draft {
    // Read the answer as a number only (no items): "10 percent" must not become an item "percent".
    let ex = extract(text, ctx, false);
    let n = &ex.numbers;
    let number = n.amounts.first().map(|a| a.value)
        .or_else(|| n.quantities.first().map(|q| q.value))
        .or_else(|| n.rates.first().map(|r| r.value))
        .or_else(|| ex.items.loose_quantities.first().map(|q| q.value))
        .or_else(|| ex.items.items.iter().find_map(|i| i.quantity));
    let reply = super::extract::classify_reply(text);
    if number.is_none() && reply == super::extract::Reply::Yes {
        d.question = Some(Spoken::new("Kitna discount? (₹ ya percent)", "कितना डिस्काउंट? रुपये या प्रतिशत?").en("How much discount? (₹ or percent)"));
        return d; // still awaiting the discount
    }
    let lower = text.to_lowercase();
    let percent = text.contains('%') || PERCENT_WORDS.iter().any(|w| lower.split(|c: char| !c.is_alphanumeric()).any(|t| t == *w));
    apply_discount(&mut d, number.unwrap_or(0.0), percent);
    refinalize(d, ctx)
}

/// Set the discount (₹, or percent of the subtotal). 0 / none / more than the bill → no discount.
fn apply_discount(d: &mut Draft, value: f64, percent: bool) {
    d.awaiting = None;
    d.question = None;
    d.choices.clear();
    d.discount_asked = true;
    let base = super::pipeline::discount_base(d).or(d.discount_base).or(d.parsed.amount);
    match base {
        Some(b) if value > 0.0 => {
            let dis = if percent { b * value / 100.0 } else { value };
            if dis < b {
                d.discount_base = Some(b);
                d.discount = Some((dis * 100.0).round() / 100.0);
            } else {
                d.discount = None;
            }
        }
        _ => d.discount = None,
    }
}
