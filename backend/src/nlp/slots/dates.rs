//! Reminder dates: "Shanivaar ko", "kal", "parso", "agle hafte", "3 din baad", "15 tarikh".
use super::quantities::{DateNumber, DateNumberKind};
use crate::nlp::types::Token;
use crate::nlp::vocab::keywords::{NEXT_WORDS, PERIOD_WORDS, RELATIVE_DAYS, WEEKDAYS};
use crate::utils::time::{add_days, next_day_of_month, weekday_of, Period};

/// The spoken date as YYYY-MM-DD, or None if no date was said. Never guesses.
pub fn extract_date(tokens: &mut [Token], dates: &[DateNumber], today: &str) -> Option<String> {
    for t in tokens.iter_mut() {
        if let Some(&wd) = WEEKDAYS.get(&t.key) {
            t.used = true;
            let diff = (wd + 7 - weekday_of(today)) % 7;
            return Some(add_days(today, if diff == 0 { 7 } else { diff as i64 })); // same weekday → next week
        }
    }
    for d in dates {
        match d.kind {
            DateNumberKind::DaysFromNow => return Some(add_days(today, d.phrase.value as i64)),
            DateNumberKind::DayOfMonth if (1.0..=31.0).contains(&d.phrase.value) => return next_day_of_month(today, d.phrase.value as u32),
            DateNumberKind::DayOfMonth => {}
        }
    }
    let next_week = tokens.iter().any(|t| NEXT_WORDS.contains(&t.key)) && tokens.iter().any(|t| PERIOD_WORDS.get(&t.key) == Some(&Period::Week));
    if next_week {
        return Some(add_days(today, 7));
    }
    // Prefer "parso" over "kal" over "aaj" if several were said.
    tokens.iter().filter_map(|t| RELATIVE_DAYS.get(&t.key)).max().map(|d| add_days(today, *d))
}
