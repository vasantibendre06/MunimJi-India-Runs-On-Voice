//! Learned intent examples: sentences the owner corrected, kept PER SHOP and used by the k-NN next to
//! the built-in examples. Learning is instant (no retraining): adding a vector is enough. One shop's
//! corrections never change how another shop is understood.
use std::sync::RwLock;

use super::embedder::Embedding;
use crate::validation::parsed::Intent;

/// A learned sentence this close to the new one is trusted over the built-in examples and the head.
pub const LEARNED_SURE: f32 = 0.93;

struct Row {
    shop: String,
    id: String,
    intent: Intent,
    v: Embedding,
}

#[derive(Default)]
pub struct LearnedExamples {
    rows: RwLock<Vec<Row>>,
}

impl LearnedExamples {
    pub fn add(&self, shop: &str, id: &str, intent: Intent, v: Embedding) {
        let mut rows = self.rows.write().expect("learned examples lock");
        rows.retain(|r| !(r.shop == shop && r.id == id));
        rows.push(Row { shop: shop.to_string(), id: id.to_string(), intent, v });
    }

    pub fn remove(&self, shop: &str, id: &str) {
        self.rows.write().expect("learned examples lock").retain(|r| !(r.shop == shop && r.id == id));
    }

    pub fn len(&self, shop: &str) -> usize {
        self.rows.read().expect("learned examples lock").iter().filter(|r| r.shop == shop).count()
    }

    /// This shop's (intent, embedding) pairs allowed by the dialogue state.
    pub fn snapshot(&self, shop: &str, allowed: Option<&[Intent]>) -> Vec<(Intent, Embedding)> {
        self.rows
            .read()
            .expect("learned examples lock")
            .iter()
            .filter(|r| r.shop == shop && allowed.is_none_or(|a| a.contains(&r.intent)))
            .map(|r| (r.intent, r.v.clone()))
            .collect()
    }
}
