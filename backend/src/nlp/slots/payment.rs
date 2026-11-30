//! Payment method and the udhaar (credit) marker.
use crate::domain::PaymentMethod;
use crate::nlp::types::Token;
use crate::nlp::vocab::keywords::{CASH_WORDS, UDHAAR_WORDS, UPI_WORDS};

pub fn extract_payment_method(tokens: &mut [Token]) -> Option<PaymentMethod> {
    let mut last: Option<(usize, PaymentMethod)> = None;
    for t in tokens.iter_mut() {
        let m = if UPI_WORDS.contains(&t.key) {
            PaymentMethod::Upi
        } else if CASH_WORDS.contains(&t.key) {
            PaymentMethod::Cash
        } else {
            continue;
        };
        t.used = true;
        // If both were said, the later one is usually the correction ("cash… nahi, UPI").
        last = Some((t.i, m));
    }
    last.map(|(_, m)| m)
}

pub fn mentions_udhaar(tokens: &mut [Token]) -> bool {
    let mut found = false;
    for t in tokens.iter_mut().filter(|t| UDHAAR_WORDS.contains(&t.key)) {
        t.used = true;
        found = true;
    }
    found
}
