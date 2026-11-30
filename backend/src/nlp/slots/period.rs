//! Query period: "aaj" / "is hafte" / "is mahine". None when not said.
use crate::nlp::types::Token;
use crate::nlp::vocab::keywords::PERIOD_WORDS;
use crate::utils::time::Period;

pub fn extract_period(tokens: &[Token]) -> Option<Period> {
    let found: Vec<Period> = tokens.iter().filter_map(|t| PERIOD_WORDS.get(&t.key).copied()).collect();
    // The widest period wins: "aaj is mahine ka" → month.
    [Period::Month, Period::Week, Period::Today].into_iter().find(|p| found.contains(p))
}
