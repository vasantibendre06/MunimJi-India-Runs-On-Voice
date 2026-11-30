//! Types shared inside the NLP layer.
use serde::{Deserialize, Serialize};

use crate::domain::{Customer, PaymentMethod, Spoken, Unit};
use crate::validation::parsed::{Intent, ParsedUtterance};

/// One word of the utterance.
#[derive(Debug, Clone)]
pub struct Token {
    pub i: usize,
    /// As spoken (Devanagari kept) — for display and speech.
    pub orig: String,
    /// Lowercase Latin after transliteration.
    pub latin: String,
    /// Phonetic key (see `resolver::phonetic`).
    pub key: String,
    /// Claimed by a slot extractor.
    pub used: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberPhrase {
    pub value: f64,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value: f64,
    pub unit: Option<Unit>,
    pub start: usize,
    pub end: usize,
    /// Said in dozens ("12 dozen" = 144 pieces): shown back as dozens.
    pub dozen: bool,
}

/// A spoken per-unit price: "110 rupaye kilo", "110 ke bhav", "rate 110".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateCandidate {
    pub value: f64,
    pub unit: Option<Unit>,
    pub start: usize,
    pub end: usize,
}

/// A number that is probably money. Higher strength = clearer ("300 rupaye" > "200 ka" > "350").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmountCandidate {
    pub value: f64,
    pub strength: u8,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSuggestion {
    pub item: String,
    pub name_hi: Option<String>,
}

/// An item mention resolved against the shop's catalogue.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemMatch {
    pub name: String,
    pub name_hi: Option<String>,
    pub spoken: String,
    pub quantity: Option<f64>,
    pub unit: Option<Unit>,
    pub known: bool,
    pub score: f64,
    pub start: usize,
    pub end: usize,
    pub stock_unit: Option<Unit>,
    pub usual_price: Option<f64>,
    /// Close to, but not clearly, a saved item → ask "Ye 'cheeni' tha?".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<ItemSuggestion>,
    /// The family was said ("chawal") and it has 2+ types → ask "Kaunsa chawal?". Holds the types.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<ItemSuggestion>,
    /// Selling rate per stock unit: from the catalogue, or told by the owner in this conversation.
    #[serde(default)]
    pub rate: Option<f64>,
    /// The owner just told this rate (saved with the entry).
    #[serde(default)]
    pub rate_is_new: bool,
    /// A type the shop doesn't have yet ("shahnai chawal") → created under this family on save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_type_of: Option<String>,
    /// The item's saved loose price (packet items sold by weight/volume), from the catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose_unit: Option<Unit>,
    /// Quantity was said in dozens ("12 dozen aam"): the card/read-back say "12 dozen (144)".
    #[serde(default)]
    pub dozen: bool,
    /// This line is a packet item sold loose ("40 gram namak"): `rate` is the loose ₹/kg (or ₹/litre)
    /// and `stock_unit` is kg (or litre).
    #[serde(default)]
    pub loose: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerMatch {
    pub id: Option<String>,
    pub name_spoken: String,
    pub display: String,
    pub display_hi: Option<String>,
    pub score: f64,
    /// Two saved customers about equally close → "Sharma ji ya Verma ji?".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ambiguous: Vec<Customer>,
    /// One saved customer somewhat close → ask before using.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maybe: Option<Customer>,
    #[serde(default)]
    pub is_new: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingPayment {
    pub txn_id: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentPrediction {
    pub intent: Intent,
    /// Cosine similarity of the nearest example.
    pub score: f64,
    /// Share of the k-NN vote that went to the winner (0..1).
    pub agreement: f64,
    /// Delexicalised text the model saw — handy for debugging and for adding examples.
    pub model_input: String,
    /// Second opinion that disagreed (asked as "X likhun ya Y?").
    #[serde(default)]
    pub alternative: Option<Intent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Choice {
    Customer { id: String, label: String },
    CustomerNew { name: String, label: String },
    Item { #[serde(rename = "for")] for_spoken: String, item: String, label: String },
    ItemNew { #[serde(rename = "for")] for_spoken: String, item: String, label: String },
    /// "Kaunsa chawal?" → a type of the family.
    Variant { #[serde(rename = "for")] for_spoken: String, item: String, label: String },
    /// "Rate se ₹200 banta hai, aapne ₹190 bola" → which amount to bill.
    Amount { value: f64, label: String },
    /// "Bikri likhun ya Maal aaya?" — the two readings of the sentence disagreed.
    Intent { intent: Intent, label: String },
    /// "Koi discount diya?" → "Nahi" (value 0).
    Discount { value: f64, label: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Awaiting {
    Amount,
    PaymentMethod,
    Customer,
    Item,
    Quantity,
    RemindOn,
    /// Rate of the item at this index in `Draft.items`.
    Rate,
    Variant,
    /// "Koi discount diya?"
    Discount,
}

/// Slot values from one utterance, kept so a follow-up answer can fill a draft.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawSlots {
    pub amount: Option<f64>,
    pub method: Option<PaymentMethod>,
    pub udhaar: bool,
    pub date: Option<String>,
    pub quantities: Vec<Quantity>,
}

/// Everything the app needs to show the confirm card, ask a question, and later commit.
/// The app sends it back unchanged with follow-up answers.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub parsed: ParsedUtterance,
    pub transcript: String,
    pub items: Vec<ItemMatch>,
    pub customer: Option<CustomerMatch>,
    pub note: Option<String>,
    pub pending_payment: Option<PendingPayment>,
    pub awaiting: Option<Awaiting>,
    pub choices: Vec<Choice>,
    pub question: Option<Spoken>,
    pub readback: Option<Spoken>,
    pub prediction: Option<IntentPrediction>,
    pub raw: RawSlots,
    /// Amount the owner said (kept to compare with the rate total).
    #[serde(default)]
    pub spoken_amount: Option<f64>,
    /// Σ quantity × rate, when every line has both.
    #[serde(default)]
    pub rate_total: Option<f64>,
    /// The owner already chose between the rate total and the spoken amount.
    #[serde(default)]
    pub amount_chosen: bool,
    /// MunimJi's first reading of the sentence, kept through every correction so the confirmed
    /// entry can be compared with it (self-learning).
    #[serde(default)]
    pub first_guess: Option<FirstGuess>,
    /// Discount given (₹) — asked before saving a sale: "Koi discount diya?".
    #[serde(default)]
    pub discount: Option<f64>,
    /// The discount question was asked (and answered or skipped) — don't ask again.
    #[serde(default)]
    pub discount_asked: bool,
    /// Amount before the discount when there are no line prices (said total).
    #[serde(default)]
    pub discount_base: Option<f64>,
}

/// Snapshot of the first parse (before any owner correction).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstGuess {
    pub intent: Intent,
    pub model_input: String,
    /// MunimJi asked "X likhun ya Y?" about the intent.
    pub asked_intent: bool,
    pub customer_id: Option<String>,
    pub customer_spoken: Option<String>,
    /// (item, quantity)
    pub items: Vec<(String, Option<f64>)>,
    pub amount: Option<f64>,
    pub method: Option<PaymentMethod>,
}

impl FirstGuess {
    pub fn of(d: &Draft) -> Self {
        let p = &d.parsed;
        Self {
            intent: p.intent,
            model_input: d.prediction.as_ref().map(|x| x.model_input.clone()).unwrap_or_default(),
            asked_intent: d.choices.iter().any(|c| matches!(c, Choice::Intent { .. })),
            customer_id: p.customer.as_ref().and_then(|c| c.id.clone()),
            customer_spoken: d.customer.as_ref().map(|c| c.name_spoken.clone()),
            items: p.items.iter().map(|i| (i.name.clone(), i.quantity)).collect(),
            amount: p.amount,
            method: p.payment_method,
        }
    }
}

/// What the shop knows, passed into every parse.
pub struct ParseContext<'a> {
    /// Which shop is speaking (its own learned sentences are used).
    pub shop_id: &'a str,
    pub today: String,
    pub customers: &'a [Customer],
    pub items: &'a [crate::domain::StockItem],
    pub pending_payment: Option<PendingPayment>,
    /// Speech-to-text confidence 0..1, if the recogniser gave one.
    pub stt_confidence: Option<f64>,
}
