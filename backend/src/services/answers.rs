//! Spoken answers to voice questions ("Is hafte sabse zyada kya bika?").
//! The NLP layer only picks metric + period; every number here is computed by `calc`.
use serde::Serialize;
use serde_json::{json, Value};

use super::calc;
use super::reports::ReportsService;
use super::stock::StockService;
use super::udhaar::UdhaarService;
use crate::domain::Spoken;
use crate::utils::format::{format_number, rupees, rupees_hi};
use crate::utils::time::Period;
use crate::validation::parsed::{ParsedUtterance, QueryMetric};

#[derive(Debug, Serialize)]
pub struct Answer {
    #[serde(flatten)]
    pub spoken: Spoken,
    pub data: Value,
}

fn period_words(p: Period) -> (&'static str, &'static str) {
    match p {
        Period::Today => ("Aaj", "आज"),
        Period::Week => ("Is hafte", "इस हफ़्ते"),
        Period::Month => ("Is mahine", "इस महीने"),
    }
}

fn period_en(p: Period) -> &'static str {
    match p {
        Period::Today => "Today",
        Period::Week => "This week",
        Period::Month => "This month",
    }
}

#[derive(Clone)]
pub struct AnswersService {
    reports: ReportsService,
    udhaar: UdhaarService,
    stock: StockService,
}

impl AnswersService {
    pub fn new(reports: ReportsService, udhaar: UdhaarService, stock: StockService) -> Self {
        Self { reports, udhaar, stock }
    }

    pub async fn answer(&self, parsed: &ParsedUtterance) -> anyhow::Result<Answer> {
        let Some(q) = &parsed.query else {
            return Ok(Answer { spoken: Spoken::new("Sawaal samajh nahi aaya.", "सवाल समझ नहीं आया।").en("I didn't understand the question."), data: Value::Null });
        };
        match q.metric {
            QueryMetric::TopItems => self.top_items(q.period).await,
            QueryMetric::Sales => self.sales(q.period).await,
            QueryMetric::UdhaarTotal => self.udhaar_total().await,
            QueryMetric::Stock => self.stock_level(parsed.items.first().map(|i| i.name.as_str())).await,
        }
    }

    async fn top_items(&self, period: Period) -> anyhow::Result<Answer> {
        let top = calc::top_items(&self.reports.entries_in(period).await?, 3);
        let (p, p_hi) = period_words(period);
        let Some(first) = top.first() else {
            return Ok(Answer { spoken: Spoken::new(format!("{p} abhi tak kuch nahi bika."), format!("{p_hi} अभी तक कुछ नहीं बिका।")).en(format!("{}: nothing sold yet.", period_en(period))), data: json!(top) });
        };
        let others: Vec<&str> = top.iter().skip(1).map(|t| t.item.as_str()).collect();
        let qty = if first.quantity > 0.0 {
            format!(" ({} {})", format_number(first.quantity), first.unit.map(|u| u.as_str()).unwrap_or(""))
        } else {
            String::new()
        };
        let then = if others.is_empty() { (String::new(), String::new()) } else { (format!(" Phir {}.", others.join(", ")), format!(" फिर {}।", others.join(", "))) };
        Ok(Answer {
            spoken: Spoken::new(
                format!("{p} sabse zyada {}{qty} bika, {} baar.{}", first.item, first.times, then.0),
                format!("{p_hi} सबसे ज़्यादा {} बिका, {} बार।{}", first.item, first.times, then.1),
            )
            .en(format!(
                "{}: {}{qty} sold the most, {} times.{}",
                period_en(period),
                crate::utils::english::item_en(&first.item),
                first.times,
                if others.is_empty() { String::new() } else { format!(" Then {}.", others.iter().map(|o| crate::utils::english::item_en(o)).collect::<Vec<_>>().join(", ")) }
            )),
            data: json!(top),
        })
    }

    async fn sales(&self, period: Period) -> anyhow::Result<Answer> {
        let s = calc::sales_summary(&self.reports.entries_in(period).await?);
        let (p, p_hi) = period_words(period);
        Ok(Answer {
            spoken: Spoken::new(
                format!("{p} {} ki bikri hui: UPI {}, cash {}, udhaar {}.", rupees(s.total), rupees(s.upi), rupees(s.cash), rupees(s.udhaar)),
                format!("{p_hi} {} की बिक्री हुई। यूपीआई {}, कैश {}, उधार {}।", rupees_hi(s.total), rupees_hi(s.upi), rupees_hi(s.cash), rupees_hi(s.udhaar)),
            )
            .en(format!("{}: sales {} — UPI {}, cash {}, credit {}.", period_en(period), rupees(s.total), rupees(s.upi), rupees(s.cash), rupees(s.udhaar))),
            data: json!(s),
        })
    }

    async fn udhaar_total(&self) -> anyhow::Result<Answer> {
        let t = self.udhaar.total().await?;
        if t.total == 0.0 {
            return Ok(Answer { spoken: Spoken::new("Kisi ka udhaar baaki nahi hai.", "किसी का उधार बाकी नहीं है।").en("Nobody owes you anything."), data: json!(t) });
        }
        let top = &t.customers[..t.customers.len().min(3)];
        let show: Vec<String> = top.iter().map(|c| format!("{} {}", c.customer.name, rupees(c.balance))).collect();
        let say: Vec<String> = top
            .iter()
            .map(|c| format!("{} {}", c.customer.name_hi.as_deref().unwrap_or(&c.customer.name), rupees_hi(c.balance)))
            .collect();
        Ok(Answer {
            spoken: Spoken::new(
                format!("Kul {} udhaar baaki hai. {}.", rupees(t.total), show.join(", ")),
                format!("कुल {} उधार बाकी है। {}।", rupees_hi(t.total), say.join(", ")),
            )
            .en(format!("Total credit outstanding: {}. {}.", rupees(t.total), show.join(", "))),
            data: json!(t),
        })
    }

    async fn stock_level(&self, item: Option<&str>) -> anyhow::Result<Answer> {
        let all = self.stock.list().await?;
        if let Some(name) = item {
            let Some(s) = all.iter().find(|s| s.item.item == name) else {
                return Ok(Answer { spoken: Spoken::new(format!("{name} stock mein nahi hai."), format!("{name} स्टॉक में नहीं है।")).en(format!("{} is not in stock.", crate::utils::english::item_en(name))), data: Value::Null });
            };
            let it = &s.item;
            let (days, days_hi) = match s.days_left {
                Some(d) => (format!(", lagbhag {} din chalega", d.round()), format!(", लगभग {} दिन चलेगा", d.round())),
                None => (String::new(), String::new()),
            };
            let days_en = s.days_left.map(|d| format!(", about {} days left", d.round())).unwrap_or_default();
            return Ok(Answer {
                spoken: Spoken::new(
                    format!("{} {} {} bacha hai{days}.", it.item, format_number(it.quantity), it.unit.as_str()),
                    format!("{} {} {} बचा है{days_hi}।", it.name_hi.as_deref().unwrap_or(&it.item), format_number(it.quantity), it.unit.as_str()),
                )
                .en(format!("{} {} {} left{days_en}.", crate::utils::english::item_en(&it.item), format_number(it.quantity), it.unit.as_str())),
                data: json!(s),
            });
        }
        let low: Vec<_> = all.iter().filter(|s| s.days_left.is_some_and(|d| d <= 3.0)).collect();
        if low.is_empty() {
            return Ok(Answer { spoken: Spoken::new("Sab cheezein theek maatra mein hain.", "सब चीज़ें ठीक मात्रा में हैं।").en("All items are well stocked."), data: json!(all) });
        }
        let show: Vec<String> = low.iter().map(|s| format!("{} {} {}", s.item.item, format_number(s.item.quantity), s.item.unit.as_str())).collect();
        let say: Vec<String> = low.iter().map(|s| s.item.name_hi.clone().unwrap_or_else(|| s.item.item.clone())).collect();
        Ok(Answer { spoken: Spoken::new(format!("Kam stock: {}.", show.join(", ")), format!("कम स्टॉक: {}।", say.join(", "))).en(format!("Low stock: {}.", show.iter().map(|x| crate::utils::english::item_en(x)).collect::<Vec<_>>().join(", "))), data: json!(low) })
    }

    /// End-of-day closing: "Aaj Rs 8,400 UPI aaya. Cash kitna aaya?"
    pub async fn closing_prompt(&self) -> anyhow::Result<Answer> {
        let s = calc::sales_summary(&self.reports.entries_in(Period::Today).await?);
        Ok(Answer {
            spoken: Spoken::new(format!("Aaj {} UPI aaya. Cash kitna aaya?", rupees(s.upi)), format!("आज {} यूपीआई आया। कैश कितना आया?", rupees_hi(s.upi))).en(format!("Today {} came in by UPI. How much cash came in?", rupees(s.upi))),
            data: json!(s),
        })
    }
}
