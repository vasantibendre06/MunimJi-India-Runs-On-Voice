//! Closed word classes (numbers, units, payment words, weekdays, honorifics…), stored by phonetic
//! key so each word is listed once per script. Sentence meaning comes from the intent model, not here.
pub mod english;
pub mod keywords;
pub mod numbers;
pub mod units;

use std::collections::{HashMap, HashSet};

use super::resolver::phonetic::phonetic_key;

pub type KeySet = HashSet<String>;

pub fn key_set(words: &[&str]) -> KeySet {
    words.iter().map(|w| phonetic_key(w)).collect()
}

pub fn key_map<V: Copy>(groups: &[(V, &[&str])]) -> HashMap<String, V> {
    let mut m = HashMap::new();
    for (value, words) in groups {
        for w in *words {
            m.insert(phonetic_key(w), *value);
        }
    }
    m
}
