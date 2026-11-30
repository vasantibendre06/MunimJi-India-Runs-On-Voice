//! Money and quantity text for the screen (Hinglish) and for speech (Devanagari).
use crate::domain::Unit;

pub fn round2(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

pub fn format_number(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{}", round2(n)) }
}

/// Indian digit grouping: 1234567 → "12,34,567".
pub fn indian_grouping(n: f64) -> String {
    let negative = n < 0.0;
    let whole = n.abs().trunc() as u64;
    let frac = n.abs().fract();
    let digits = whole.to_string();
    let grouped = if digits.len() <= 3 {
        digits
    } else {
        let (head, tail) = digits.split_at(digits.len() - 3);
        let mut parts: Vec<String> = Vec::new();
        let mut h = head.to_string();
        while h.len() > 2 {
            parts.insert(0, h[h.len() - 2..].to_string());
            h.truncate(h.len() - 2);
        }
        if !h.is_empty() {
            parts.insert(0, h);
        }
        format!("{},{}", parts.join(","), tail)
    };
    let frac_part = if frac > 0.0 { format!("{}", round2(frac)).trim_start_matches('0').to_string() } else { String::new() };
    format!("{}{grouped}{frac_part}", if negative { "-" } else { "" })
}

pub fn rupees(n: f64) -> String {
    format!("Rs {}", indian_grouping(n))
}

pub fn rupees_hi(n: f64) -> String {
    format!("{} रुपये", indian_grouping(n))
}

fn unit_hi(u: Unit) -> &'static str {
    match u {
        Unit::Kg => "किलो",
        Unit::G => "ग्राम",
        Unit::L => "लीटर",
        Unit::Ml => "एमएल",
        Unit::Pcs => "पीस",
        Unit::Pack => "पैकेट",
        Unit::Dozen => "दर्जन",
    }
}

/// Hindi voices read "0.25" digit by digit, so speak the word instead.
fn quantity_hi(q: f64) -> String {
    match (q * 100.0).round() as i64 {
        25 => "पाव".into(),
        50 => "आधा".into(),
        75 => "पौना".into(),
        150 => "डेढ़".into(),
        250 => "ढाई".into(),
        _ => format_number(q),
    }
}

/// "2 kg chawal"
pub fn item_text(name: &str, quantity: Option<f64>, unit: Option<Unit>) -> String {
    match quantity {
        None => name.to_string(),
        Some(q) => match unit {
            Some(u) => format!("{} {} {name}", format_number(q), u.as_str()),
            None => format!("{} {name}", format_number(q)),
        },
    }
}

/// "2 किलो चावल"
pub fn item_speech(name: &str, name_hi: Option<&str>, quantity: Option<f64>, unit: Option<Unit>) -> String {
    let label = name_hi.unwrap_or(name);
    match quantity {
        None => label.to_string(),
        Some(q) => match unit {
            Some(u) => format!("{} {} {label}", quantity_hi(q), unit_hi(u)),
            None => format!("{} {label}", quantity_hi(q)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_indian_style() {
        assert_eq!(indian_grouping(240.0), "240");
        assert_eq!(indian_grouping(8400.0), "8,400");
        assert_eq!(indian_grouping(1234567.0), "12,34,567");
        assert_eq!(rupees(2000.0), "Rs 2,000");
    }
}
