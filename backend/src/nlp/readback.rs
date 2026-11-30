//! Confirm-card text: "2 kg chawal, tel, Sharma ji, Rs 240, UPI. Sahi hai?" in Hinglish, Hindi and English.
use super::types::{CustomerMatch, ItemMatch};
use super::vocab::keywords::WEEKDAY_NAMES;
use crate::domain::{PaymentMethod, Spoken};
use crate::utils::english::item_en;
use crate::utils::format::{format_number, item_speech, item_text, rupees, rupees_hi};
use crate::utils::time::{add_days, weekday_of};
use crate::validation::parsed::{Intent, ParsedUtterance};

fn method_words(m: PaymentMethod) -> (&'static str, &'static str) {
    match m {
        PaymentMethod::Upi => ("UPI", "यूपीआई"),
        PaymentMethod::Cash => ("cash", "कैश"),
    }
}

/// English for "aaj" / "kal" / "Shanivaar (05/12)".
fn day_en(day: &str, today: &str) -> String {
    if day == today {
        return "today".into();
    }
    if day == add_days(today, 1) {
        return "tomorrow".into();
    }
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    format!("{} ({}/{})", DAYS[weekday_of(day) as usize % 7], &day[8..10], &day[5..7])
}

/// "aaj" / "kal" / "Shanivaar (05/12)" and the Hindi word for speech.
pub fn day_label(day: &str, today: &str) -> (String, String) {
    if day == today {
        return ("aaj".into(), "आज".into());
    }
    if day == add_days(today, 1) {
        return ("kal".into(), "कल".into());
    }
    let (en, hi) = WEEKDAY_NAMES[weekday_of(day) as usize];
    (format!("{en} ({}/{})", &day[8..10], &day[5..7]), hi.into())
}

pub struct ReadbackInput<'a> {
    pub parsed: &'a ParsedUtterance,
    pub items: &'a [ItemMatch],
    pub customer: Option<&'a CustomerMatch>,
    pub note: Option<&'a str>,
    pub today: &'a str,
    /// Σ quantity × rate when every line has both.
    pub rate_total: Option<f64>,
    /// (discount, subtotal) when a discount was given.
    pub discount: Option<(f64, f64)>,
}

/// "2 kg basmati chawal ₹200" when the line price is known, else "2 kg basmati chawal".
fn line_text(i: &ItemMatch) -> String {
    let base = match dozens(i) {
        Some(dz) => format!("{} dozen {} ({})", crate::utils::format::format_number(dz), i.name, crate::utils::format::format_number(i.quantity.unwrap_or_default())),
        None => item_text(&i.name, i.quantity, i.unit),
    };
    match line_total(i) {
        Some(t) => format!("{base} {}", rupees(t)),
        None => base,
    }
}

/// "2 kg sugar Rs 90" / "12 dozen mango (144) Rs 1,440".
fn line_en(i: &ItemMatch) -> String {
    let name = item_en(&i.name);
    let base = match dozens(i) {
        Some(dz) => format!("{} dozen {name} ({})", format_number(dz), format_number(i.quantity.unwrap_or_default())),
        None => item_text(&name, i.quantity, i.unit),
    };
    match line_total(i) {
        Some(t) => format!("{base} {}", rupees(t)),
        None => base,
    }
}

fn line_speech(i: &ItemMatch) -> String {
    let base = match dozens(i) {
        Some(dz) => format!("{} दर्जन {}", crate::utils::format::format_number(dz), i.name_hi.as_deref().unwrap_or(&i.name)),
        None => item_speech(&i.name, i.name_hi.as_deref(), i.quantity, i.unit),
    };
    match line_total(i) {
        Some(t) => format!("{base} {}", rupees_hi(t)),
        None => base,
    }
}

/// Dozens, when the owner said the quantity in dozens.
fn dozens(i: &ItemMatch) -> Option<f64> {
    i.quantity.filter(|_| i.dozen).map(|q| q / 12.0)
}

fn line_total(i: &ItemMatch) -> Option<f64> {
    let q = i.quantity?;
    let r = i.rate?;
    let q = match i.stock_unit {
        Some(su) => crate::utils::units::to_stock_unit(Some(q), i.unit, su)?,
        None => q,
    };
    Some((q * r * 100.0).round() / 100.0)
}

pub fn readback(r: &ReadbackInput<'_>) -> Option<Spoken> {
    let p = r.parsed;
    let mut show: Vec<String> = Vec::new();
    let mut say: Vec<String> = Vec::new();
    let mut en: Vec<String> = Vec::new();
    let cust_show = r.customer.map(|c| c.display.clone());
    let cust_say = r.customer.map(|c| c.display_hi.clone().unwrap_or_else(|| c.display.clone()));
    let items_show = || r.items.iter().map(line_text).collect::<Vec<_>>();
    let items_say = || r.items.iter().map(line_speech).collect::<Vec<_>>();
    let items_en = || r.items.iter().map(line_en).collect::<Vec<_>>();

    match p.intent {
        Intent::LogSale | Intent::LogUdhaar | Intent::LogRestock | Intent::LogExpense => {
            let prefix = match p.intent {
                Intent::LogRestock => Some(("Maal aaya:", "माल आया:", "Stock received:")),
                Intent::LogExpense => Some(("Kharcha:", "खर्चा:", "Expense:")),
                _ => None,
            };
            show.extend(items_show());
            say.extend(items_say());
            en.extend(items_en());
            if let Some(n) = r.note {
                show.push(n.into());
                say.push(n.into());
                en.push(item_en(n));
            }
            en.extend(cust_show.clone());
            show.extend(cust_show);
            say.extend(cust_say);
            if let Some(s) = &p.supplier {
                show.push(s.clone());
                say.push(s.clone());
                en.push(s.clone());
            }
            if let Some(a) = p.amount {
                // UPI paid a different amount than the rates add up to: say so (bill shows the difference).
                match r.rate_total.filter(|t| (t - a).abs() >= 0.5 && p.source == crate::domain::Source::UpiVerified) {
                    Some(t) => {
                        show.push(format!("rate se {}, mila {}", rupees(t), rupees(a)));
                        say.push(format!("रेट से {}, मिले {}", rupees_hi(t), rupees_hi(a)));
                        en.push(format!("by rate {}, received {}", rupees(t), rupees(a)));
                    }
                    None => {
                        if let Some((dis, sub)) = r.discount.filter(|(dis, _)| *dis >= 0.5) {
                            show.push(format!("subtotal {}, discount {}", rupees(sub), rupees(dis)));
                            say.push(format!("कुल {}, छूट {}", rupees_hi(sub), rupees_hi(dis)));
                            en.push(format!("subtotal {}, discount {}", rupees(sub), rupees(dis)));
                            say.push(format!("देने हैं {}", rupees_hi(a)));
                        } else {
                            say.push(format!("कुल {}", rupees_hi(a)));
                        }
                        show.push(format!("total {}", rupees(a)));
                        en.push(format!("total {}", rupees(a)));
                    }
                }
            }
            if p.intent == Intent::LogUdhaar {
                show.push("udhaar".into());
                say.push("उधार".into());
                en.push("on credit (udhaar)".into());
            } else if let Some(m) = p.payment_method {
                let (s, h) = method_words(m);
                show.push(s.into());
                say.push(h.into());
                en.push(s.into());
            }
            if let Some((ps, ph, pe)) = prefix {
                return Some(
                    Spoken::new(format!("{ps} {}. Sahi hai?", show.join(", ")), format!("{ph} {}। सही है?", say.join(", ")))
                        .en(format!("{pe} {}. Is this correct?", en.join(", "))),
                );
            }
        }
        Intent::SettleUdhaar => {
            let amt = p.amount.map(rupees).unwrap_or_else(|| "?".into());
            let amt_hi = p.amount.map(rupees_hi).unwrap_or_default();
            let who = cust_show.unwrap_or_else(|| "?".into());
            en.push(format!("{who} paid {amt}"));
            show.push(format!("{who} ne {amt} diye"));
            say.push(format!("{} ने {amt_hi} दिए", cust_say.unwrap_or_default()));
            if let Some(m) = p.payment_method {
                let (s, h) = method_words(m);
                show.push(s.into());
                say.push(h.into());
                en.push(s.into());
            }
            show.push("(udhaar se kam hoga)".into());
            say.push("उधार से कम होगा".into());
            en.push("(reduces their credit)".into());
        }
        Intent::SetStock => {
            return Some(
                Spoken::new(format!("Stock set: {}. Sahi hai?", items_show().join(", ")), format!("स्टॉक: {}। सही है?", items_say().join(", ")))
                    .en(format!("Set stock: {}. Is this correct?", items_en().join(", "))),
            );
        }
        Intent::SetReminder => {
            let rem = p.reminder.as_ref()?;
            if let Some(item) = &rem.item {
                let label = r.items.first().and_then(|i| i.name_hi.clone()).unwrap_or_else(|| item.clone());
                let when = match rem.stock_below {
                    Some(b) => format!("{b} se kam hone par"),
                    None => "3 din ka stock bachne par".into(),
                };
                let when_en = match rem.stock_below {
                    Some(b) => format!("below {b}"),
                    None => "when 3 days of stock are left".into(),
                };
                return Some(
                    Spoken::new(format!("{item} kam hone par bataunga ({when}). Sahi hai?"), format!("{label} कम होने पर बताऊँगा। सही है?"))
                        .en(format!("I'll tell you when {} runs low ({when_en}). Is this correct?", item_en(item))),
                );
            }
            let (amt, amt_hi) = match p.amount {
                Some(a) => (format!("ka {}", rupees(a)), format!("का {}", rupees_hi(a))),
                None => ("ka udhaar".into(), "का उधार".into()),
            };
            let (day, day_hi) = rem.remind_on.as_deref().map(|d| day_label(d, r.today)).unwrap_or(("?".into(), String::new()));
            let day_e = rem.remind_on.as_deref().map(|d| day_en(d, r.today)).unwrap_or_else(|| "?".into());
            let amt_e = p.amount.map(rupees).unwrap_or_else(|| "their credit".into());
            let who = cust_show.unwrap_or_default();
            return Some(
                Spoken::new(format!("Yaad dilana: {who} {amt}, {day}. Sahi hai?"), format!("{} {amt_hi}, {day_hi} को याद दिलाऊँगा। सही है?", cust_say.unwrap_or_default()))
                    .en(format!("Reminder: {who}, {amt_e}, {day_e}. Is this correct?")),
            );
        }
        Intent::SetRate => {
            let per = |i: &ItemMatch| match i.stock_unit {
                Some(u) => format!("/{}", u.as_str()),
                None => String::new(),
            };
            let lines: Vec<String> = r.items.iter().filter_map(|i| i.rate.map(|v| format!("{} {}{}", i.name, rupees(v), per(i)))).collect();
            let lines_hi: Vec<String> = r.items.iter().filter_map(|i| i.rate.map(|v| format!("{} {}", i.name_hi.as_deref().unwrap_or(&i.name), rupees_hi(v)))).collect();
            let lines_en: Vec<String> = r.items.iter().filter_map(|i| i.rate.map(|v| format!("{} {}{}", item_en(&i.name), rupees(v), per(i)))).collect();
            return Some(
                Spoken::new(format!("Naya rate: {}. Sahi hai?", lines.join(", ")), format!("नया रेट: {}। सही है?", lines_hi.join(", ")))
                    .en(format!("New rate: {}. Is this correct?", lines_en.join(", "))),
            );
        }
        Intent::CorrectLast => {
            return Some(Spoken::new("Pichli entry radd karke ulta (reversal) likhun?", "पिछली एंट्री रद्द करूँ?").en("Cancel the last entry (write a reversal)?"));
        }
        Intent::Query | Intent::Unknown => return None,
    }
    Some(Spoken::new(format!("{}. Sahi hai?", show.join(", ")), format!("{}। सही है?", say.join(", "))).en(format!("{}. Is this correct?", en.join(", "))))
}
