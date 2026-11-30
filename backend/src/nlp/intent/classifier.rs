//! k-nearest-neighbour classifier over embedded example sentences.
//! Teaching a new phrasing = adding a line to `examples.rs`; vectors are computed at startup (~200 ms).
use std::collections::HashMap;
use std::hash::Hash;

use super::embedder::{dot, Embedder, Embedding};

const K: usize = 5;
/// Vote weight = exp((similarity − best) / T). Small T: a near-exact example dominates instead of being
/// outvoted by several merely similar ones (classes have different numbers of examples).
const TEMPERATURE: f32 = 0.02;

pub struct KnnClassifier<L> {
    examples: Vec<(L, Embedding)>,
}

#[derive(Debug, Clone)]
pub struct Prediction<L> {
    pub label: L,
    /// Cosine similarity of the nearest example.
    pub score: f64,
    /// Share of the top-K similarity mass that voted for `label` (0..1).
    pub agreement: f64,
}

impl<L: Copy + Eq + Hash> KnnClassifier<L> {
    /// `texts` are already delexicalised (same transform as at prediction time).
    pub fn train(embedder: &Embedder, labelled: &[(L, String)]) -> anyhow::Result<Self> {
        let examples = labelled.iter().map(|(l, t)| Ok((*l, embedder.embed(t)?))).collect::<anyhow::Result<_>>()?;
        Ok(Self { examples })
    }

    pub fn predict(&self, v: &[f32]) -> Option<Prediction<L>> {
        self.predict_within(v, None)
    }

    /// Like `predict`, but only labels in `allowed` can win (dialogue state narrows the answer).
    pub fn predict_within(&self, v: &[f32], allowed: Option<&[L]>) -> Option<Prediction<L>> {
        self.predict_with(v, allowed, &[])
    }

    /// Like `predict_within`, with extra examples (the shop's learned sentences) voting alongside.
    pub fn predict_with(&self, v: &[f32], allowed: Option<&[L]>, extra: &[(L, Embedding)]) -> Option<Prediction<L>> {
        let mut scored: Vec<(L, f32)> = self
            .examples
            .iter()
            .chain(extra.iter())
            .filter(|(l, _)| allowed.is_none_or(|a| a.contains(l)))
            .map(|(l, e)| (*l, dot(v, e)))
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.truncate(K);
        let top_score = f64::from(scored.first()?.1);
        let best = scored.first()?.1;
        let mut votes: HashMap<L, f32> = HashMap::new();
        for (l, s) in &scored {
            *votes.entry(*l).or_default() += ((s - best) / TEMPERATURE).exp();
        }
        let total: f32 = votes.values().sum();
        let (label, mass) = votes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        Some(Prediction { label, score: top_score, agreement: if total > 0.0 { f64::from(mass / total) } else { 0.0 } })
    }
}
