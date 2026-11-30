//! Runs every slot extractor and resolver over one utterance, in a fixed order.
//! Used for full utterances and for follow-up fragments ("300", "Nahi, 3 kilo").
use super::normalizer::tokenizer::tokenize;
use super::resolver::customers::find_customer;
use super::resolver::items::{find_items, ItemSlots};
use super::slots::dates::extract_date;
use super::slots::payment::{extract_payment_method, mentions_udhaar};
use super::slots::period::extract_period;
use super::slots::quantities::{extract_numbers, NumberSlots};
use super::types::{CustomerMatch, ParseContext, RawSlots, Token};
use super::vocab::keywords::{CALCULATE_WORDS, FROM_WORDS, NO_WORDS, REMOVE_WORDS, STOPWORDS, YES_WORDS};
use crate::domain::PaymentMethod;
use crate::utils::time::Period;

pub struct Extracted {
    pub tokens: Vec<Token>,
    pub numbers: NumberSlots,
    pub method: Option<PaymentMethod>,
    pub udhaar: bool,
    pub date: Option<String>,
    pub period: Option<Period>,
    pub customer: Option<CustomerMatch>,
    pub items: ItemSlots,
    /// Words before "se" that aren't items: the supplier in a restock.
    pub supplier: Option<String>,
    /// Leftover content words (an expense's "bijli bill").
    pub note: Option<String>,
    /// "calculate karo", "jod do": bill = Σ quantity × rate.
    pub calculate: bool,
    /// "tel hata do", "nikaal do": remove the named items from the cart.
    pub remove: bool,
}

impl Extracted {
    pub fn amount(&self) -> Option<f64> {
        self.numbers.amounts.first().map(|a| a.value)
    }

    pub fn raw(&self) -> RawSlots {
        RawSlots {
            amount: self.amount(),
            method: self.method,
            udhaar: self.udhaar,
            date: self.date.clone(),
            quantities: self.items.loose_quantities.clone(),
        }
    }
}

/// `allow_new_items`: unknown words may become new items (sales, restocks) or stay as note text.
pub fn extract(text: &str, ctx: &ParseContext<'_>, allow_new_items: bool) -> Extracted {
    let mut tokens = tokenize(text);
    let calculate = tokens.iter().any(|t| CALCULATE_WORDS.contains(&t.key));
    let remove = tokens.iter().any(|t| REMOVE_WORDS.contains(&t.key));
    for t in tokens.iter_mut().filter(|t| CALCULATE_WORDS.contains(&t.key) || REMOVE_WORDS.contains(&t.key)) {
        t.used = true;
    }
    // Yes/no words are replies, not content.
    for t in tokens.iter_mut().filter(|t| YES_WORDS.contains(&t.key) || NO_WORDS.contains(&t.key)) {
        t.used = true;
    }
    let numbers = extract_numbers(&mut tokens);
    let method = extract_payment_method(&mut tokens);
    let udhaar = mentions_udhaar(&mut tokens);
    let date = extract_date(&mut tokens, &numbers.dates, &ctx.today);
    let period = extract_period(&tokens);
    let customer = find_customer(&mut tokens, ctx.customers, ctx.items);
    let supplier = take_supplier(&mut tokens, ctx);
    let items = find_items(&mut tokens, ctx.items, &numbers.quantities, allow_new_items);
    let note = leftover_note(&tokens);
    Extracted { tokens, numbers, method, udhaar, date, period, customer, items, supplier, note, calculate, remove }
}

/// "Agarwal Traders se …" → "Agarwal Traders", if those words aren't catalogue items.
fn take_supplier(tokens: &mut [Token], ctx: &ParseContext<'_>) -> Option<String> {
    let se = tokens.iter().position(|t| FROM_WORDS.contains(&t.key))?;
    let mut start = se;
    while start > 0 {
        let t = &tokens[start - 1];
        let is_item = ctx.items.iter().any(|it| super::resolver::phonetic::phonetic_key(&it.item) == t.key);
        if t.used || STOPWORDS.contains(&t.key) || is_item {
            break;
        }
        start -= 1;
    }
    if start == se {
        return None;
    }
    let words: Vec<String> = tokens[start..se].iter().map(|t| capitalize(&t.latin)).collect();
    for t in &mut tokens[start..se] {
        t.used = true;
    }
    Some(words.join(" "))
}

fn leftover_note(tokens: &[Token]) -> Option<String> {
    let words: Vec<&str> = tokens.iter().filter(|t| !t.used && !STOPWORDS.contains(&t.key)).map(|t| t.orig.as_str()).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Reply to "Sahi hai?" / "Message bhejun?".
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reply {
    Yes,
    No,
    Other,
}

/// Classifies a short reply. "Nahi, 3 kilo" is `No` (the app then sends it as a correction).
pub fn classify_reply(text: &str) -> Reply {
    let tokens = tokenize(text);
    if tokens.iter().any(|t| NO_WORDS.contains(&t.key)) {
        Reply::No
    } else if tokens.iter().any(|t| YES_WORDS.contains(&t.key)) || tokens.windows(2).any(|w| w[0].key == "lik" && w[1].key == "do") {
        Reply::Yes
    } else {
        Reply::Other
    }
}
