//! Required fields per intent, and the one short question to ask for the first missing one.
use super::types::{Awaiting, Choice, ItemMatch};
use crate::domain::Spoken;
use crate::utils::english::item_en;
use crate::utils::format::{item_speech, rupees, rupees_hi};
use crate::validation::parsed::{Intent, ParsedUtterance};

/// Missing fields in the order they should be asked, each with its question.
pub fn missing_fields(p: &ParsedUtterance, items: &[ItemMatch]) -> Vec<(Awaiting, Spoken)> {
    let mut out = Vec::new();
    let mut ask = |cond: bool, field: Awaiting, show: &str, say: &str, en: &str| {
        if cond {
            out.push((field, Spoken::new(show, say).en(en)));
        }
    };
    match p.intent {
        Intent::LogSale => {
            ask(p.amount.is_none(), Awaiting::Amount, "Kitne rupaye?", "कितने रुपये?", "How much (₹)?");
            ask(p.payment_method.is_none(), Awaiting::PaymentMethod, "Cash ya UPI? Ya udhaar?", "कैश या यूपीआई? या उधार?", "Cash or UPI? Or on credit (udhaar)?");
        }
        Intent::LogUdhaar => {
            ask(p.customer.is_none(), Awaiting::Customer, "Kiske naam udhaar?", "किसके नाम उधार?", "Credit for whom?");
            ask(p.amount.is_none(), Awaiting::Amount, "Kitne rupaye?", "कितने रुपये?", "How much (₹)?");
        }
        Intent::SettleUdhaar => {
            ask(p.customer.is_none(), Awaiting::Customer, "Kisne diye?", "किसने दिए?", "Who paid?");
            ask(p.amount.is_none(), Awaiting::Amount, "Kitne rupaye diye?", "कितने रुपये दिए?", "How much did they pay (₹)?");
            ask(p.payment_method.is_none(), Awaiting::PaymentMethod, "Cash mein diye ya UPI?", "कैश में दिए या यूपीआई?", "Paid in cash or UPI?");
        }
        Intent::LogExpense => ask(p.amount.is_none(), Awaiting::Amount, "Kitne rupaye?", "कितने रुपये?", "How much (₹)?"),
        Intent::LogRestock => {
            ask(items.is_empty(), Awaiting::Item, "Kya maal aaya?", "क्या माल आया?", "What stock arrived?");
            if let Some(it) = items.iter().find(|i| i.quantity.is_none()) {
                let show = format!("{} kitna aaya?", it.name);
                let say = format!("{} कितना आया?", item_speech(&it.name, it.name_hi.as_deref(), None, None));
                let en = format!("How much {} arrived?", item_en(&it.name));
                ask(true, Awaiting::Quantity, &show, &say, &en);
            }
            ask(p.amount.is_none(), Awaiting::Amount, "Kitne rupaye ka aaya?", "कितने रुपये का आया?", "What did it cost (₹)?");
        }
        Intent::SetStock => ask(items.is_empty(), Awaiting::Item, "Kis cheez ka stock?", "किस चीज़ का स्टॉक?", "Stock of which item?"),
        Intent::SetReminder => {
            let r = p.reminder.as_ref();
            let is_stock = r.is_some_and(|r| r.item.is_some());
            if !is_stock {
                ask(p.customer.is_none(), Awaiting::Customer, "Kiska udhaar yaad dilana hai?", "किसका उधार याद दिलाना है?", "Whose credit should I remind about?");
                ask(r.and_then(|r| r.remind_on.as_ref()).is_none(), Awaiting::RemindOn, "Kab yaad dilaun?", "कब याद दिलाऊँ?", "When should I remind?");
            }
        }
        Intent::SetRate => ask(items.is_empty(), Awaiting::Item, "Kis cheez ka rate?", "किस चीज़ का रेट?", "Rate of which item?"),
        Intent::Query | Intent::CorrectLast | Intent::Unknown => {}
    }
    out
}

pub fn not_understood() -> Spoken {
    Spoken::new("Samajh nahi aaya. Dobara boliye?", "समझ नहीं आया। दोबारा बोलिए?").en("I didn't understand. Please say it again?")
}

pub fn please_check() -> Spoken {
    Spoken::new("Pakka nahi samjha. Ek baar dekh lijiye, sahi hai?", "पक्का नहीं समझा। एक बार देख लीजिए, सही है?").en("I'm not sure I got that. Please check — is this correct?")
}

/// English unit for questions ("₹ per kg").
fn unit_en(it: &ItemMatch) -> &'static str {
    match it.stock_unit.or(it.unit) {
        Some(crate::domain::Unit::Kg) => "kg",
        Some(crate::domain::Unit::G) => "gram",
        Some(crate::domain::Unit::L) => "litre",
        Some(crate::domain::Unit::Ml) => "ml",
        Some(crate::domain::Unit::Pack) => "packet",
        Some(crate::domain::Unit::Dozen) => "dozen",
        Some(crate::domain::Unit::Pcs) | None => "piece",
    }
}

fn unit_word(it: &ItemMatch) -> (&'static str, &'static str) {
    // A new item has no stock unit yet: use the unit it was said in ("2 kilo pyaaz" → per kilo).
    match it.stock_unit.or(it.unit) {
        Some(crate::domain::Unit::Kg) => ("kilo", "किलो"),
        Some(crate::domain::Unit::G) => ("gram", "ग्राम"),
        Some(crate::domain::Unit::L) => ("litre", "लीटर"),
        Some(crate::domain::Unit::Ml) => ("ml", "एमएल"),
        Some(crate::domain::Unit::Pack) => ("packet", "पैकेट"),
        Some(crate::domain::Unit::Dozen) => ("dozen", "दर्जन"),
        Some(crate::domain::Unit::Pcs) | None => ("piece", "पीस"),
    }
}

/// "Kaunsa chawal? Basmati, Tukda, ya koi aur?" with one button per known type.
pub fn variant_question(it: &ItemMatch) -> (Spoken, Vec<Choice>) {
    let labels: Vec<String> = it.variants.iter().map(|v| v.name_hi.clone().unwrap_or_else(|| v.item.clone())).collect();
    let family_hi = it.name_hi.clone().unwrap_or_else(|| it.name.clone());
    // Open question: the known types are suggestions, any other type name is accepted (and added).
    let q = Spoken::new(
        format!("Kaunsa {}? {}, ya koi aur?", it.name, labels.join(", ")),
        format!("कौन सा {family_hi}? {}, या कोई और?", labels.join(", ")),
    )
    .en(format!("Which {}? {}, or another?", item_en(&it.name), it.variants.iter().map(|v| item_en(&v.item)).collect::<Vec<_>>().join(", ")));
    let choices = it
        .variants
        .iter()
        .zip(&labels)
        .map(|(v, l)| Choice::Variant { for_spoken: it.spoken.clone(), item: v.item.clone(), label: l.clone() })
        .collect();
    (q, choices)
}

/// "Basmati chawal ka rate kya hai? (₹ per kilo)"
pub fn rate_question(it: &ItemMatch) -> Spoken {
    if it.loose {
        // "40 gram namak": namak is sold by the packet; the loose price is asked once, then remembered.
        let (u, u_hi) = unit_word(it);
        let name_hi = item_speech(&it.name, it.name_hi.as_deref(), None, None);
        return Spoken::new(format!("{} khula kitne ka {u}? (₹ per {u})", it.name), format!("{name_hi} खुला कितने का {u_hi}?"))
            .en(format!("What is the loose price of {}? (₹ per {})", item_en(&it.name), unit_en(it)));
    }
    let (u, u_hi) = unit_word(it);
    Spoken::new(
        format!("{} ka rate kya hai? (₹ per {u})", it.name),
        format!("{} का रेट क्या है? एक {u_hi} का कितना?", it.name_hi.as_deref().unwrap_or(&it.name)),
    )
    .en(format!("What is the rate of {}? (₹ per {})", item_en(&it.name), unit_en(it)))
}

/// "Tel kitna?" — needed to compute the bill when no amount was said.
pub fn quantity_question(it: &ItemMatch) -> Spoken {
    Spoken::new(format!("{} kitna?", it.name), format!("{} कितना?", it.name_hi.as_deref().unwrap_or(&it.name))).en(format!("How much {}?", item_en(&it.name)))
}

/// "Rate se ₹200 banta hai, aapne ₹190 bola. Kaunsa likhun?" with both amounts as buttons.
pub fn amount_mismatch_question(calc: f64, said: f64) -> (Spoken, Vec<Choice>) {
    let q = Spoken::new(
        format!("Rate se {} banta hai, aapne {} bola. Kaunsa likhun?", rupees(calc), rupees(said)),
        format!("रेट से {} बनता है, आपने {} बोला। कौन सा लिखूँ?", rupees_hi(calc), rupees_hi(said)),
    )
    .en(format!("By rate it comes to {}, you said {}. Which should I write?", rupees(calc), rupees(said)));
    let choices = vec![
        Choice::Amount { value: calc, label: format!("{} (rate se)", rupees(calc)) },
        Choice::Amount { value: said, label: format!("{} (jo bola)", rupees(said)) },
    ];
    (q, choices)
}

/// Asked after the owner confirms a sale, before saving: "Koi discount diya?" (+ a "Nahi" button).
pub fn discount_question() -> (Spoken, Vec<Choice>) {
    (
        Spoken::new("Koi discount diya? (Nahi / ₹ / percent)", "कोई डिस्काउंट दिया?").en("Any discount given? (No / ₹ / percent)"),
        vec![Choice::Discount { value: 0.0, label: "Nahi".into() }],
    )
}
