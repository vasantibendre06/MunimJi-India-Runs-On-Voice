//! Speech → `Draft`. The intent model decides what the sentence means; slot extractors and
//! resolvers fill the fields; anything unclear becomes one short question. Never writes.
use std::sync::Arc;

use super::extract::{extract, Extracted};
use super::intent::IntentModel;
use super::questions::{amount_mismatch_question, missing_fields, not_understood, please_check, quantity_question, rate_question, variant_question};
use super::readback::{readback, ReadbackInput};
use super::types::{Awaiting, Choice, Draft, IntentPrediction, ItemMatch, ParseContext};
use crate::domain::{PaymentMethod, Source, Spoken};
use crate::utils::format::{rupees, rupees_hi};
use crate::utils::units::to_stock_unit;
use crate::validation::parsed::{CustomerRef, Intent, ParsedItem, ParsedUtterance, QueryMetric, QuerySpec, ReminderSpec};
use crate::utils::time::Period;

/// Confidence below this always shows the "please check" question (spec: 0.7).
pub const CONFIRM_BELOW: f64 = 0.7;
/// "Over 5 times the item's usual price, re-confirm."
const PRICE_SANITY_FACTOR: f64 = 5.0;

#[derive(Clone)]
pub struct Parser {
    model: Arc<IntentModel>,
}

fn allows_new_items(intent: Intent) -> bool {
    matches!(intent, Intent::LogSale | Intent::LogUdhaar | Intent::LogRestock | Intent::SetStock)
}

impl Parser {
    pub fn new(model: Arc<IntentModel>) -> Self {
        Self { model }
    }

    // ---- self-learning (see services::learning)
    pub fn learn(&self, shop: &str, id: &str, intent: Intent, model_input: &str) -> anyhow::Result<Vec<f32>> {
        self.model.learn(shop, id, intent, model_input)
    }
    pub fn remember(&self, shop: &str, id: &str, intent: Intent, v: Vec<f32>) {
        self.model.remember(shop, id, intent, v);
    }
    pub fn forget(&self, shop: &str, id: &str) {
        self.model.forget(shop, id);
    }
    pub fn learned_count(&self, shop: &str) -> usize {
        self.model.learned_count(shop)
    }

    /// Re-read a sentence with the intent the owner chose ("Bikri likhun ya Maal aaya?" → Bikri).
    pub fn parse_as(&self, text: &str, ctx: &ParseContext<'_>, intent: Intent) -> anyhow::Result<Draft> {
        self.parse_inner(text, ctx, Some(intent))
    }

    pub fn parse(&self, text: &str, ctx: &ParseContext<'_>) -> anyhow::Result<Draft> {
        self.parse_inner(text, ctx, None)
    }

    fn parse_inner(&self, text: &str, ctx: &ParseContext<'_>, forced: Option<Intent>) -> anyhow::Result<Draft> {
        // Dialogue state: answering "Rs 240 aaye, kis cheez ke liye?" can only describe that sale
        // (or cancel the last entry), so the model chooses only between those.
        let allowed: Option<&[Intent]> = ctx.pending_payment.as_ref().map(|_| &[Intent::LogSale, Intent::CorrectLast][..]);
        let mut pred = self.model.classify_within(text, ctx.customers, ctx.items, allowed, ctx.shop_id)?;
        if let Some(f) = forced {
            pred.intent = f;
            pred.alternative = None;
            pred.agreement = 1.0;
        }
        let mut intent = pred.intent;
        if ctx.pending_payment.is_some() && intent == Intent::Unknown {
            intent = Intent::LogSale;
        }
        let mut ex = extract(text, ctx, allows_new_items(intent));
        // Safety check: a restock with no restock word ("aaya", "mangwaya"…), or a payback with no payback
        // word ("diye", "jama"…), is often a misread sale/udhaar → ask instead of saving silently.
        if forced.is_none() {
            let has = |set: &crate::nlp::vocab::KeySet| ex.tokens.iter().any(|t| set.contains(&t.key));
            use crate::nlp::vocab::keywords::{ARRIVAL_WORDS, GAVE_WORDS, PAYBACK_WORDS, RESTOCK_WORDS};
            let said = |w: &str| ex.tokens.iter().any(|t| t.key == crate::nlp::resolver::phonetic::phonetic_key(w));
            // "Sharma ji ne 300 diye" / "...ne udhaar ke 180 return kiye" = money back; "X ko ... diya" = goods given.
            let to_them = said("ko") || said("को");
            let payback = has(&PAYBACK_WORDS) || ((said("ne") || said("ने")) && has(&GAVE_WORDS) && !to_them);
            let read_as = intent;
            // The likelier reading goes first (shown and read back); the model's guess is the other button.
            fn flip(to: Intent, intent: &mut Intent, pred: &mut crate::nlp::intent::IntentResult) {
                if *intent != to {
                    pred.alternative = Some(*intent);
                    *intent = to;
                }
            }
            if intent == Intent::LogRestock && !has(&RESTOCK_WORDS) {
                flip(Intent::LogSale, &mut intent, &mut pred);
            } else if intent == Intent::SettleUdhaar && !payback {
                flip(if ex.udhaar { Intent::LogUdhaar } else { Intent::LogSale }, &mut intent, &mut pred);
            } else if matches!(intent, Intent::LogUdhaar | Intent::LogSale) && payback && ex.customer.is_some() && !to_them && ex.items.items.is_empty()
                && (intent == Intent::LogUdhaar || ex.udhaar || has(&PAYBACK_WORDS))
            {
                flip(Intent::SettleUdhaar, &mut intent, &mut pred);
            } else if intent == Intent::LogSale && has(&crate::nlp::vocab::keywords::EXPENSE_STRONG) && ex.customer.is_none() {
                // "20 litre petrol ka kharcha 2000": the word "kharcha" makes it an expense.
                flip(Intent::LogExpense, &mut intent, &mut pred);
            } else if intent == Intent::LogExpense && ex.numbers.quantities.iter().any(|q| q.unit.is_some()) && !has(&crate::nlp::vocab::keywords::EXPENSE_WORDS) {
                // "aadha dozen kela 60 rupaye dozen": goods by quantity are sold; an expense is "bijli ka bill".
                flip(Intent::LogSale, &mut intent, &mut pred);
            } else if intent == Intent::SetRate && ex.numbers.quantities.iter().any(|q| q.unit.is_some()) {
                // "मुझे 2 kg tomato दो, 30 rupees kilo वाला": a quantity is being sold; a rate update has none.
                flip(Intent::LogSale, &mut intent, &mut pred);
            } else if matches!(intent, Intent::LogSale | Intent::SetStock) && has(&ARRIVAL_WORDS) && ex.customer.is_none() {
                flip(Intent::LogRestock, &mut intent, &mut pred);
            }
            // Don't offer readings the sentence has no sign of: "Maal aaya?" with no arrival/restock word,
            // "Rate badla?" when a quantity is being sold.
            let quantity_said = ex.numbers.quantities.iter().any(|q| q.unit.is_some());
            match pred.alternative {
                Some(Intent::LogRestock) if !has(&RESTOCK_WORDS) && !has(&ARRIVAL_WORDS) => pred.alternative = None,
                Some(Intent::SetRate) if quantity_said && intent == Intent::LogSale => pred.alternative = None,
                // an expense has no "1 dozen aam" / "2 kilo cheeni"
                Some(Intent::LogExpense) if quantity_said && !ex.items.items.is_empty() => pred.alternative = None,
                // "Udhaar wapas mila?" only when something was paid back ("jama", "diye", "return"…)
                Some(Intent::SettleUdhaar) if !payback => pred.alternative = None,
                _ => {}
            }
            if allows_new_items(intent) != allows_new_items(read_as) {
                ex = extract(text, ctx, allows_new_items(intent));
            }
        }
        // Udhaar is a credit status on a sale, carried by an explicit word ("udhaar", "baaki", "khate").
        // An explicit credit word with a customer is a credit sale even if the model guessed sale/restock
        // ("रमेश को दो किलो चावल दिया, उधार"). A credit word alone on a sale also means udhaar.
        let credit_sale_guess = matches!(intent, Intent::LogSale) || (intent == Intent::LogRestock && ex.customer.is_some());
        if credit_sale_guess && ex.udhaar && ctx.pending_payment.is_none() {
            intent = Intent::LogUdhaar;
        }

        let mut parsed = ParsedUtterance::empty(intent);
        let mut items = ex.items.items.clone();
        let mut note = None;
        self.fill_fields(&mut parsed, &mut items, &mut note, &ex, text, ctx)?;

        let mut draft = Draft {
            parsed,
            transcript: text.to_string(),
            items,
            customer: ex.customer.clone(),
            note,
            pending_payment: if intent == Intent::LogSale { ctx.pending_payment.clone() } else { None },
            awaiting: None,
            choices: Vec::new(),
            question: None,
            readback: None,
            prediction: Some(IntentPrediction { intent: pred.intent, score: pred.score, agreement: pred.agreement, model_input: pred.model_input, alternative: pred.alternative }),
            raw: ex.raw(),
            spoken_amount: None,
            rate_total: None,
            amount_chosen: false,
            first_guess: None,
            discount: None,
            discount_asked: false,
            discount_base: None,
        };
        // What the owner actually said, to compare with Σ quantity × rate (not the bank's UPI amount).
        if draft.pending_payment.is_none() && matches!(intent, Intent::LogSale | Intent::LogUdhaar) {
            if ex.calculate {
                // "tum calculate karo": the owner wants the rate total, not a spoken amount.
                draft.parsed.amount = None;
                draft.amount_chosen = true;
            } else {
                draft.spoken_amount = draft.parsed.amount;
            }
        }
        add_clarifying_choices(&mut draft, &ex);
        if draft.choices.is_empty()
            && let Some(alt) = pred.alternative.filter(|a| *a != intent)
        {
            let (q, choices) = intent_question(intent, alt);
            draft.question = Some(q);
            draft.choices = choices;
        }
        draft.parsed.confidence = confidence(&draft, &ex, ctx.stt_confidence);
        finalize(&mut draft, &ctx.today);
        draft.first_guess = Some(crate::nlp::types::FirstGuess::of(&draft));
        Ok(draft)
    }

    fn fill_fields(&self, p: &mut ParsedUtterance, items: &mut Vec<ItemMatch>, note: &mut Option<String>, ex: &Extracted, text: &str, ctx: &ParseContext<'_>) -> anyhow::Result<()> {
        p.customer = ex.customer.as_ref().map(|c| CustomerRef { id: c.id.clone(), name_spoken: Some(c.name_spoken.clone()) });
        let amount = ex.amount();
        match p.intent {
            Intent::LogSale => match &ctx.pending_payment {
                Some(pay) => {
                    p.payment_method = Some(PaymentMethod::Upi);
                    p.amount = Some(pay.amount);
                    p.source = Source::UpiVerified;
                }
                None => {
                    p.payment_method = ex.method;
                    p.amount = amount;
                }
            },
            Intent::LogUdhaar => p.amount = amount,
            _ => {}
        }
        // Spoken per-unit prices ("110 rupaye kilo") are this sale's rates (saved as new rates);
        // a bare number right after an item that is near its rate is read as the rate, not the total.
        if matches!(p.intent, Intent::LogSale | Intent::LogUdhaar) {
            crate::nlp::pricing::normalize_units(items); // unit/rate basis first, then spoken prices on top
            assign_spoken_rates(items, &ex.numbers.rates);
            if ctx.pending_payment.is_none() {
                for used in assign_line_prices(items, &ex.numbers.amounts) {
                    if p.amount == Some(used) {
                        p.amount = ex.numbers.amounts.iter().find(|a| a.strength >= 4).map(|a| a.value); // only a "total N" remains the bill
                    }
                }
            }
            if ctx.pending_payment.is_none()
                && let Some(a) = ex.numbers.amounts.first()
                && p.amount == Some(a.value)
                && bare_number_is_rate(items, a)
            {
                p.amount = None;
            }
            // Owner's rule: a price said right after the one item ("1 litre tel 170 ka", "2 kilo cheeni 100")
            // is that line's price → rate = price ÷ quantity (a "(naya rate)" when it differs).
            if ctx.pending_payment.is_none() {
                single_line_price(items, &ex.numbers.amounts, p.amount);
            }
        }
        match p.intent {
            Intent::LogSale | Intent::LogUdhaar => {}
            Intent::SettleUdhaar | Intent::LogExpense => {
                p.amount = amount;
                p.payment_method = ex.method;
                if p.intent == Intent::LogExpense {
                    // Expense words are a note, not stock items.
                    *note = ex.note.clone();
                    items.retain(|i| i.known);
                }
            }
            Intent::LogRestock => {
                p.amount = amount;
                p.payment_method = ex.method;
                p.supplier = ex.supplier.clone();
            }
            Intent::SetStock => items.retain(|i| i.quantity.is_some()),
            Intent::SetReminder => {
                if ex.customer.is_some() {
                    p.reminder = Some(ReminderSpec { remind_on: ex.date.clone(), stock_below: None, item: None, customer_id: ex.customer.as_ref().and_then(|c| c.id.clone()) });
                    p.amount = amount;
                    items.clear();
                } else if let Some(first) = items.iter().find(|i| i.known) {
                    let below = ex.items.loose_quantities.first().map(|q| q.value).or(first.quantity);
                    p.reminder = Some(ReminderSpec { remind_on: None, stock_below: below, item: Some(first.name.clone()), customer_id: None });
                    let mut watched = first.clone();
                    watched.quantity = None;
                    watched.unit = None;
                    *items = vec![watched];
                } else {
                    p.reminder = Some(ReminderSpec { remind_on: ex.date.clone(), stock_below: None, item: None, customer_id: None });
                    p.amount = amount;
                    items.clear();
                }
            }
            Intent::Query => {
                let metric = self.model.query_metric(text, ctx.customers, ctx.items)?;
                let period = ex.period.unwrap_or(if metric == QueryMetric::TopItems { Period::Week } else { Period::Today });
                p.query = Some(QuerySpec { metric, period });
                items.retain(|i| i.known);
            }
            Intent::SetRate => {
                // "basmati 110, tukda 55", "besan ka bhav 55": each item takes the nearest price after it
                // (else before) — plain numbers and rate phrases alike.
                let prices: Vec<crate::nlp::types::AmountCandidate> = ex.numbers.amounts.iter().copied()
                    .chain(ex.numbers.rates.iter().map(|r| crate::nlp::types::AmountCandidate { value: r.value, strength: 3, start: r.start, end: r.end }))
                    .collect();
                let mut used = vec![false; prices.len()];
                let mut quantities_as_rates: Vec<(usize, f64)> = ex.items.loose_quantities.iter().map(|q| (q.start, q.value)).collect();
                for it in items.iter_mut() {
                    let next_item_start = usize::MAX;
                    let pick = prices.iter().enumerate()
                        .filter(|(k, a)| !used[*k] && a.start > it.end && a.start < next_item_start)
                        .min_by_key(|(_, a)| a.start - it.end)
                        .or_else(|| prices.iter().enumerate().filter(|(k, a)| !used[*k] && a.end < it.start).max_by_key(|(_, a)| a.end));
                    if let Some((k, a)) = pick {
                        used[k] = true;
                        it.rate = Some(a.value);
                    } else if let Some(pos) = quantities_as_rates.iter().position(|(start, _)| *start > it.end) {
                        it.rate = Some(quantities_as_rates.remove(pos).1); // "cheeni 48 kilo" → rate 48 per kg
                    } else if let Some(q) = it.quantity.take() {
                        it.rate = Some(q); // "tel 165 litre" parsed as a quantity: it is the rate per litre
                    }
                    it.rate_is_new = it.rate.is_some();
                    it.quantity = None;
                    it.unit = None;
                }
                items.retain(|i| i.known || !i.variants.is_empty());
            }
            Intent::CorrectLast | Intent::Unknown => items.clear(),
        }
        Ok(())
    }
}

/// "Sharma ji ya Verma ji?" and "Ye 'cheeni' tha?" — buttons the app shows with the question.
fn add_clarifying_choices(d: &mut Draft, ex: &Extracted) {
    if let Some(c) = &ex.customer {
        if let [a, b] = c.ambiguous.as_slice() {
            d.question = Some(Spoken::new(format!("{} ya {}?", a.name, b.name), format!("{} या {}?", a.name_hi.as_deref().unwrap_or(&a.name), b.name_hi.as_deref().unwrap_or(&b.name))).en(format!("{} or {}?", a.name, b.name)));
            d.choices = vec![Choice::Customer { id: a.id.clone(), label: a.name.clone() }, Choice::Customer { id: b.id.clone(), label: b.name.clone() }];
            d.awaiting = Some(Awaiting::Customer);
            return;
        }
        if let Some(m) = &c.maybe {
            d.question = Some(Spoken::new(format!("{} ki baat hai?", m.name), format!("{} की बात है?", m.name_hi.as_deref().unwrap_or(&m.name))).en(format!("Do you mean {}?", m.name)));
            d.choices = vec![
                Choice::Customer { id: m.id.clone(), label: m.name.clone() },
                Choice::CustomerNew { name: c.name_spoken.clone(), label: format!("Naya: {}", c.name_spoken) },
            ];
            d.awaiting = Some(Awaiting::Customer);
            return;
        }
    }
    if let Some(u) = d.items.iter().find(|i| !i.suggestions.is_empty()) {
        let first = &u.suggestions[0];
        d.question = Some(Spoken::new(format!("Ye '{}' tha?", first.item), format!("ये {} था?", first.name_hi.as_deref().unwrap_or(&first.item))).en(format!("Did you mean '{}'?", crate::utils::english::item_en(&first.item))));
        d.choices = u
            .suggestions
            .iter()
            .map(|s| Choice::Item { for_spoken: u.spoken.clone(), item: s.item.clone(), label: s.item.clone() })
            .chain(std::iter::once(Choice::ItemNew { for_spoken: u.spoken.clone(), item: u.spoken.clone(), label: format!("Naya: {}", u.spoken) }))
            .collect();
        d.awaiting = Some(Awaiting::Item);
    }
}

fn confidence(d: &Draft, ex: &Extracted, stt: Option<f64>) -> f64 {
    let Some(pred) = &d.prediction else { return 0.5 };
    if d.parsed.intent == Intent::Unknown {
        return 0.3;
    }
    let mut c: f64 = 0.95;
    if pred.agreement < 0.5 {
        c *= 0.75; // the nearest examples disagree
    }
    if pred.score < 0.85 {
        c *= 0.85;
    }
    for it in d.items.iter().filter(|i| i.known) {
        c *= it.score.max(0.85);
    }
    if !ex.items.unsure.is_empty() {
        c *= 0.7;
    }
    if ex.customer.as_ref().is_some_and(|c| c.id.is_none() && !c.is_new) {
        c *= 0.7;
    }
    if ex.numbers.amounts.len() > 1 && d.parsed.intent != Intent::Query {
        c -= 0.1;
    }
    if let Some(s) = stt.filter(|s| *s > 0.0) {
        c *= (s / 0.85).min(1.0);
    }
    (c.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

/// Amount far above what the items usually cost → re-confirm (misheard number).
fn price_warning(d: &Draft) -> Option<Spoken> {
    let amount = d.parsed.amount?;
    if !matches!(d.parsed.intent, Intent::LogSale | Intent::LogUdhaar) || d.items.is_empty() || d.amount_chosen {
        return None;
    }
    let mut expected = 0.0;
    for it in &d.items {
        let (Some(price), Some(stock_unit), true) = (it.rate.or(it.usual_price), it.stock_unit, it.known) else { return None };
        expected += to_stock_unit(it.quantity, it.unit, stock_unit)? * price;
    }
    (expected > 0.0 && amount > PRICE_SANITY_FACTOR * expected).then(|| {
        Spoken::new(format!("{}? Ye usual se bahut zyada hai. Sahi hai?", rupees(amount)), format!("{}? ये आम से बहुत ज़्यादा है। सही है?", rupees_hi(amount)))
            .en(format!("{}? That's much more than usual. Is this correct?", rupees(amount)))
    })
}

/// A list with a price after each item: "2 kg onion 40 per kg aur 1 packet biscuit 30 rupees",
/// "do kg aalu 25 per kg, ek packet bread 40 ka". A money number (not "total N") sitting right after
/// an unpriced item — before the next item — is that line's price (rate = price ÷ quantity).
/// After the LAST item it only counts when the list already has per-item prices (otherwise
/// "…aur 2 packet maggi, 100 rupaye" is the bill total). Returns the amounts used.
fn assign_line_prices(items: &mut [ItemMatch], amounts: &[crate::nlp::types::AmountCandidate]) -> Vec<f64> {
    let mut used = Vec::new();
    if items.len() < 2 {
        return used;
    }
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items[i].start);
    for (k, &i) in order.iter().enumerate() {
        let next_start = order.get(k + 1).map(|&j| items[j].start);
        let is_last = next_start.is_none();
        let priced_elsewhere = items.iter().enumerate().any(|(j, it)| j != i && it.rate_is_new);
        if items[i].rate.is_some() || (is_last && !priced_elsewhere && used.is_empty()) {
            continue;
        }
        let it_end = items[i].end;
        let Some(a) = amounts.iter().filter(|a| a.strength < 4 && a.start > it_end && next_start.is_none_or(|s| a.end < s)).min_by_key(|a| a.start) else { continue };
        let Some(q) = items[i].quantity.filter(|q| *q > 0.0) else { continue };
        let it = &mut items[i];
        let q_stock = it.stock_unit.and_then(|su| to_stock_unit(Some(q), it.unit, su)).unwrap_or(q);
        it.rate = Some(a.value / q_stock);
        it.rate_is_new = true;
        if it.stock_unit.is_none() {
            it.stock_unit = crate::nlp::pricing::price_unit_for_line(it);
        }
        used.push(a.value);
    }
    used
}

/// One item with a quantity, no rate told, and a money number (not "total N") anywhere in the
/// sentence — "2 kilo cheeni 100", "Ramesh ke khate mein 1200 likho, ek darjan soap": line price.
fn single_line_price(items: &mut [ItemMatch], amounts: &[crate::nlp::types::AmountCandidate], bill: Option<f64>) {
    let [it] = items else { return };
    if it.rate_is_new {
        return; // a rate phrase ("110 rupaye kilo") or the near-rate rule already set it
    }
    let (Some(q), Some(said)) = (it.quantity.filter(|q| *q > 0.0), bill) else { return };
    let Some(a) = amounts.iter().find(|a| a.value == said) else { return };
    if a.strength >= 4 {
        return; // "total 300" stays the bill amount (Σ qty × rate shown next to it)
    }
    let q = it.stock_unit.and_then(|su| to_stock_unit(Some(q), it.unit, su)).unwrap_or(q);
    let rate = said / q;
    if it.rate.is_none_or(|r| (r - rate).abs() > 0.005) {
        it.rate = Some(rate);
        it.rate_is_new = true;
        if it.stock_unit.is_none() {
            it.stock_unit = crate::nlp::pricing::price_unit_for_line(it);
        }
    }
}

/// Each spoken rate goes to the nearest item before it (else the first item after it).
pub fn assign_spoken_rates(items: &mut [ItemMatch], rates: &[crate::nlp::types::RateCandidate]) {
    for r in rates {
        let target = items.iter().enumerate().filter(|(_, it)| it.end < r.start).max_by_key(|(_, it)| it.end).map(|(i, _)| i)
            .or_else(|| items.iter().position(|it| it.start > r.end));
        if let Some(i) = target {
            items[i].rate = Some(r.value);
            items[i].rate_is_new = true;
        }
    }
}

/// "do kilo basmati 110": 110 is right after the item, close to its usual rate (₹100) and far from
/// the total (₹200) → it's the rate. Only for a bare number (no "rupaye"/"ka"/"total").
fn bare_number_is_rate(items: &mut [ItemMatch], a: &crate::nlp::types::AmountCandidate) -> bool {
    if a.strength > 1 || items.len() != 1 {
        return false;
    }
    let it = &mut items[0];
    let (Some(q), Some(rate)) = (it.quantity, it.rate) else { return false };
    if it.end >= a.start || (q - 1.0).abs() < 1e-9 || it.rate_is_new {
        return false;
    }
    let near_rate = (a.value - rate).abs() <= 0.5 * rate;
    let nearer_rate_than_total = (a.value - rate).abs() < (a.value - q * rate).abs();
    if near_rate && nearer_rate_than_total {
        it.rate = Some(a.value);
        it.rate_is_new = true;
        return true;
    }
    false
}

/// "1 kg basmati" said twice → one line of 2 kg. Same item + same (or no) unit only.
fn merge_duplicates(items: &mut Vec<ItemMatch>) {
    let mut out: Vec<ItemMatch> = Vec::with_capacity(items.len());
    for it in items.drain(..) {
        let same = out.iter_mut().find(|o| o.name == it.name && o.variants.is_empty() && it.variants.is_empty() && (o.unit == it.unit || o.quantity.is_none() || it.quantity.is_none()));
        match same {
            Some(o) => {
                o.quantity = match (o.quantity, it.quantity) {
                    (Some(a), Some(b)) => Some(a + b),
                    (a, b) => a.or(b),
                };
                if o.unit.is_none() {
                    o.unit = it.unit;
                }
                if it.rate_is_new {
                    o.rate = it.rate;
                    o.rate_is_new = true;
                }
            }
            None => out.push(it),
        }
    }
    *items = out;
}

/// One line has no price but the owner said the amount: that line's rate is what's left.
/// "2 packet hair color, 240" → ₹120/packet; "2 kilo pyaaz aur 1 kilo cheeni (₹45), 125" → pyaaz ₹40/kg.
/// Marked as a new rate, so the read-back shows it and the owner can correct it.
fn derive_missing_rate(items: &mut [ItemMatch], said: Option<f64>) {
    let Some(said) = said else { return };
    let missing: Vec<usize> = (0..items.len()).filter(|&i| items[i].rate.is_none()).collect();
    let [m] = missing.as_slice() else { return };
    let others: Option<f64> = items.iter().enumerate().filter(|(i, _)| i != m).map(|(_, it)| line_value(it)).sum();
    let it = &mut items[*m];
    let (Some(others), Some(q)) = (others, it.quantity) else { return };
    let q = it.stock_unit.and_then(|su| to_stock_unit(Some(q), it.unit, su)).unwrap_or(q);
    let rest = said - others;
    if q > 0.0 && rest > 0.0 {
        it.rate = Some(rest / q); // unrounded, so qty × rate gives back exactly what was said (shown rounded)
        it.rate_is_new = true;
        if it.stock_unit.is_none() {
            it.stock_unit = crate::nlp::pricing::price_unit_for_line(it); // a new item is priced per the unit it was said in
        }
    }
}

/// quantity × rate for one line (in the stock unit), if both are known.
fn line_value(it: &ItemMatch) -> Option<f64> {
    let (q, r) = (it.quantity?, it.rate?);
    let q = it.stock_unit.and_then(|su| to_stock_unit(Some(q), it.unit, su)).unwrap_or(q);
    Some(q * r)
}

/// Σ quantity × rate (in the stock unit) when every line has both; per-line totals are filled in.
fn rate_total(items: &mut [ItemMatch]) -> Option<f64> {
    let mut total = 0.0;
    let mut complete = !items.is_empty();
    for it in items.iter_mut() {
        let line = match (it.quantity, it.rate, it.stock_unit) {
            (Some(q), Some(r), Some(su)) => to_stock_unit(Some(q), it.unit, su).map(|q| (q * r * 100.0).round() / 100.0),
            (Some(q), Some(r), None) => Some((q * r * 100.0).round() / 100.0),
            _ => None,
        };
        match line {
            Some(l) => total += l,
            None => complete = false,
        }
    }
    complete.then_some((total * 100.0).round() / 100.0)
}

/// Recompute parsed items, the next question, read-back and `needs_confirmation`.
/// Order: clarifying choice > type ("Kaunsa chawal?") > rate > quantity (only if no amount said)
/// > missing field > rate total vs spoken amount > 5× price check > low confidence.
pub fn finalize(d: &mut Draft, today: &str) {
    merge_duplicates(&mut d.items);
    let selling = matches!(d.parsed.intent, Intent::LogSale | Intent::LogUdhaar);
    if selling {
        crate::nlp::pricing::normalize_units(&mut d.items);
    }
    if selling && d.pending_payment.is_none() && !d.amount_chosen {
        derive_missing_rate(&mut d.items, d.spoken_amount);
    }
    d.rate_total = if selling { rate_total(&mut d.items) } else { None };
    // The bill is always the rate total when every line has qty × rate (computed by code, no question),
    // recomputed whenever the cart changes. Only an explicit correction ("nahi, 190") overrides it.
    if selling && d.pending_payment.is_none() && !d.amount_chosen {
        if let Some(t) = d.rate_total {
            d.parsed.amount = Some(t);
        }
    }
    // Discount ("Koi discount diya?" → "20"): bill = subtotal − discount, recomputed on every change.
    if selling && d.pending_payment.is_none()
        && let Some(dis) = d.discount
        && let Some(base) = discount_base(d)
    {
        d.parsed.amount = Some((((base - dis).max(0.0)) * 100.0).round() / 100.0);
    }
    d.parsed.items = d.items.iter().map(|i| ParsedItem { name: i.name.clone(), quantity: i.quantity, unit: i.unit, rate: i.rate, rate_unit: i.stock_unit, loose: i.loose }).collect();

    let has_choice_question = !d.choices.is_empty() && d.question.is_some();
    if !has_choice_question {
        d.choices.clear();
        d.awaiting = None;
        d.question = None;
        let needs_type = d.items.iter().find(|i| !i.variants.is_empty()).cloned();
        let needs_rate = if selling || d.parsed.intent == Intent::SetRate {
            d.items.iter().find(|i| i.rate.is_none() && (i.known || i.new_type_of.is_some() || i.quantity.is_some())).cloned()
        } else {
            None
        };
        let needs_qty = if selling && d.spoken_amount.is_none() && d.pending_payment.is_none() {
            d.items.iter().find(|i| i.quantity.is_none() && i.rate.is_some()).cloned()
        } else {
            None
        };
        // No longer asked (owner's choice): the rate total is used; the read-back mentions what was said.
        let mismatch: Option<(f64, f64)> = None;
        let missing = missing_fields(&d.parsed, &d.items);
        if d.parsed.intent == Intent::Unknown {
            d.question = Some(not_understood());
        } else if let Some(it) = needs_type {
            let (q, choices) = variant_question(&it);
            d.question = Some(q);
            d.choices = choices;
            d.awaiting = Some(Awaiting::Variant);
        } else if let Some(it) = needs_rate {
            d.question = Some(rate_question(&it));
            d.awaiting = Some(Awaiting::Rate);
        } else if let Some(it) = needs_qty {
            d.question = Some(quantity_question(&it));
            d.awaiting = Some(Awaiting::Quantity);
        } else if let Some((field, q)) = missing.into_iter().next() {
            d.awaiting = Some(field);
            d.question = Some(q);
        } else if let Some((calc, said)) = mismatch {
            let (q, choices) = amount_mismatch_question(calc, said);
            d.question = Some(q);
            d.choices = choices;
            d.awaiting = Some(Awaiting::Amount);
        } else if let Some(w) = price_warning(d) {
            d.question = Some(w);
        } else if d.parsed.confidence < CONFIRM_BELOW && d.parsed.intent != Intent::Query {
            d.question = Some(please_check());
        }
    }
    d.parsed.needs_confirmation = d.question.is_some() || d.parsed.confidence < CONFIRM_BELOW;
    d.parsed.confirmation_question = d.question.as_ref().map(|q| q.show.clone());
    let subtotal = d.discount.and(discount_base(d));
    d.readback = readback(&ReadbackInput { parsed: &d.parsed, items: &d.items, customer: d.customer.as_ref(), note: d.note.as_deref(), today, rate_total: d.rate_total, discount: d.discount.zip(subtotal) });
    // Said a different amount than the rates give: mention it (no question), so "nahi, 190" can override.
    if let (Some(said), Some(amount), Some(rb)) = (d.spoken_amount, d.parsed.amount, d.readback.as_mut())
        && selling && !d.amount_chosen && d.discount.is_none() && (said - amount).abs() >= 0.5
    {
        rb.show = rb.show.replace(". Sahi hai?", &format!(" (aapne {} bola tha — badalna ho to boliye). Sahi hai?", rupees(said)));
        rb.say = rb.say.replace("। सही है?", &format!("। आपने {} बोला था। सही है?", rupees_hi(said)));
        rb.en = rb.en.take().map(|e| e.replace(". Is this correct?", &format!(" (you said {} — say it to change). Is this correct?", rupees(said))));
    }
}

fn intent_label(i: Intent) -> (&'static str, &'static str, &'static str) {
    match i {
        Intent::LogSale => ("Bikri", "बिक्री", "Sale"),
        Intent::LogUdhaar => ("Udhaar diya", "उधार दिया", "Credit given"),
        Intent::SettleUdhaar => ("Udhaar wapas mila", "उधार वापस मिला", "Credit paid back"),
        Intent::LogExpense => ("Kharcha", "खर्चा", "Expense"),
        Intent::LogRestock => ("Maal aaya", "माल आया", "Stock received"),
        Intent::SetStock => ("Stock ginti", "स्टॉक गिनती", "Stock count"),
        Intent::SetReminder => ("Yaad dilana", "याद दिलाना", "Reminder"),
        Intent::Query => ("Sawaal", "सवाल", "Question"),
        Intent::CorrectLast => ("Pichli entry radd", "पिछली एंट्री रद्द", "Cancel last entry"),
        Intent::SetRate => ("Rate badla", "रेट बदला", "Rate change"),
        Intent::Unknown => ("Kuch aur", "कुछ और", "Something else"),
    }
}

/// What the discount is taken off: the rate total (lines priced), else the amount before the discount.
pub fn discount_base(d: &Draft) -> Option<f64> {
    if !d.amount_chosen && let Some(t) = d.rate_total {
        return Some(t);
    }
    d.discount_base
}

/// The two readings disagreed: "Bikri likhun ya Maal aaya?" with one button each.
fn intent_question(a: Intent, b: Intent) -> (Spoken, Vec<Choice>) {
    let ((la, ha, ea), (lb, hb, eb)) = (intent_label(a), intent_label(b));
    (
        Spoken::new(format!("{la} likhun ya {lb}?"), format!("{ha} लिखूँ या {hb}?")).en(format!("Write it as {ea} or {eb}?")),
        vec![Choice::Intent { intent: a, label: la.into() }, Choice::Intent { intent: b, label: lb.into() }],
    )
}
