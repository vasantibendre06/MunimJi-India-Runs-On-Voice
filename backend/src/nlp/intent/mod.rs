//! Intent understanding with the local embedding model.
pub mod classifier;
pub mod embedder;
pub mod examples;
pub mod head;
pub mod memory;

use std::path::Path;

use classifier::KnnClassifier;
use embedder::{Embedder, Embedding};
use head::SoftmaxHead;
use memory::{LearnedExamples, LEARNED_SURE};

use super::delexicalize::delexicalize;
use crate::db::seed::SEED_CUSTOMERS;
use crate::domain::{Customer, StockItem};
use crate::validation::parsed::{Intent, QueryMetric};

/// Below this nearest-example similarity the sentence is unlike anything we know → "unknown".
pub const MIN_SCORE: f64 = 0.80;

/// The loaded model plus the two classifiers. Build once at startup; share via `Arc`.
pub struct IntentModel {
    pub embedder: Embedder,
    intents: KnnClassifier<Intent>,
    metrics: KnnClassifier<QueryMetric>,
    /// Trained classifier (models/<model>/intent_head.json). When present it picks the intent;
    /// k-NN still decides "unlike anything we know" (Unknown). Absent → k-NN only.
    head: Option<SoftmaxHead>,
    /// The shop's corrected sentences (self-learning), added at runtime.
    learned: LearnedExamples,
}

pub const HEAD_FILE: &str = "intent_head.json";

#[derive(Debug, Clone)]
pub struct IntentResult {
    pub intent: Intent,
    /// The trained head's different opinion, if any → ask the owner which one.
    pub alternative: Option<Intent>,
    pub score: f64,
    pub agreement: f64,
    pub model_input: String,
}

/// Names/items used to delexicalise the training examples (the demo catalogue plus common surnames).
fn training_vocabulary() -> (Vec<Customer>, Vec<StockItem>) {
    let mut customers: Vec<Customer> = SEED_CUSTOMERS
        .iter()
        .map(|(id, name, name_hi, _)| Customer { id: (*id).into(), name: (*name).into(), name_hi: Some((*name_hi).into()), phone: None, created_at: String::new(), aliases: vec![] })
        .collect();
    for (name, hi) in [("Mishra ji", "मिश्रा जी"), ("Singh sahab", "सिंह साहब")] {
        customers.push(Customer { id: name.into(), name: name.into(), name_hi: Some(hi.into()), phone: None, created_at: String::new(), aliases: vec![] });
    }
    let items = crate::db::seed::catalogue(None);
    (customers, items)
}

impl IntentModel {
    pub fn load(model_dir: &Path) -> anyhow::Result<Self> {
        let embedder = Embedder::load(model_dir)?;
        let (customers, items) = training_vocabulary();
        let delex = |t: &str| delexicalize(t, &customers, &items);
        let intents: Vec<(Intent, String)> =
            examples::intent_examples().iter().flat_map(|(l, xs)| xs.iter().map(|x| (*l, delex(x)))).collect();
        let metrics: Vec<(QueryMetric, String)> =
            examples::query_metric_examples().iter().flat_map(|(l, xs)| xs.iter().map(|x| (*l, delex(x)))).collect();
        let model_name = model_dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let head = SoftmaxHead::load(&model_dir.join(HEAD_FILE))?.filter(|h| h.model == model_name);
        Ok(Self {
            intents: KnnClassifier::train(&embedder, &intents)?,
            metrics: KnnClassifier::train(&embedder, &metrics)?,
            embedder,
            head,
            learned: LearnedExamples::default(),
        })
    }

    pub fn has_trained_head(&self) -> bool {
        self.head.is_some()
    }

    /// Embedding of the delexicalised sentence (what the classifiers see). Used for training.
    pub fn features(&self, text: &str, customers: &[Customer], items: &[StockItem]) -> anyhow::Result<Embedding> {
        self.embedder.embed(&delexicalize(text, customers, items))
    }

    /// Intent of an utterance, using the shop's own customers/items for delexicalisation.
    pub fn classify(&self, text: &str, customers: &[Customer], items: &[StockItem]) -> anyhow::Result<IntentResult> {
        self.classify_within(text, customers, items, None, "")
    }

    /// Classify, allowing only `allowed` intents (e.g. answering "Rs 240 aaye, kis cheez ke liye?").
    /// `shop`: whose learned sentences count (each shop learns only from its own corrections).
    pub fn classify_within(&self, text: &str, customers: &[Customer], items: &[StockItem], allowed: Option<&[Intent]>, shop: &str) -> anyhow::Result<IntentResult> {
        let model_input = delexicalize(text, customers, items);
        let v = self.embedder.embed(&model_input)?;
        let learned = self.learned.snapshot(shop, allowed);
        // The owner already taught this sentence (or one almost identical): their answer wins.
        if let Some((label, sim)) = learned.iter().map(|(l, e)| (*l, embedder::dot(&v, e))).max_by(|a, b| a.1.total_cmp(&b.1))
            && sim >= LEARNED_SURE
        {
            return Ok(IntentResult { intent: label, alternative: None, score: f64::from(sim), agreement: 1.0, model_input });
        }
        let p = self.intents.predict_with(&v, allowed, &learned);
        // Second opinion: k-NN (generalises better to new phrasings) decides; the trained head must
        // agree, otherwise confidence drops so MunimJi asks instead of guessing.
        if let (Some(head), Some(knn)) = (&self.head, &p) {
            let (label, prob) = head.predict(&v, allowed).into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Intent::Unknown, 0.0));
            let intent = if knn.score >= MIN_SCORE { knn.label } else { Intent::Unknown };
            let disagree = label != knn.label && intent != Intent::Unknown;
            let agreement = if disagree { knn.agreement.min(0.3) } else { knn.agreement.max(f64::from(prob)) };
            return Ok(IntentResult { intent, alternative: disagree.then_some(label), score: knn.score, agreement, model_input });
        }
        Ok(match p {
            Some(p) if p.score >= MIN_SCORE => IntentResult { intent: p.label, alternative: None, score: p.score, agreement: p.agreement, model_input },
            Some(p) => IntentResult { intent: Intent::Unknown, alternative: None, score: p.score, agreement: p.agreement, model_input },
            None => IntentResult { intent: Intent::Unknown, alternative: None, score: 0.0, agreement: 0.0, model_input },
        })
    }

    /// Self-learning: remember that this (delexicalised) sentence means `intent`. Returns its vector
    /// so it can be stored and reloaded without re-embedding.
    pub fn learn(&self, shop: &str, id: &str, intent: Intent, model_input: &str) -> anyhow::Result<Embedding> {
        let v = self.embedder.embed(model_input)?;
        self.learned.add(shop, id, intent, v.clone());
        Ok(v)
    }

    /// Reload a stored lesson (startup).
    pub fn remember(&self, shop: &str, id: &str, intent: Intent, v: Embedding) {
        self.learned.add(shop, id, intent, v);
    }

    pub fn forget(&self, shop: &str, id: &str) {
        self.learned.remove(shop, id);
    }

    pub fn learned_count(&self, shop: &str) -> usize {
        self.learned.len(shop)
    }

    pub fn query_metric(&self, text: &str, customers: &[Customer], items: &[StockItem]) -> anyhow::Result<QueryMetric> {
        let v = self.embedder.embed(&delexicalize(text, customers, items))?;
        Ok(self.metrics.predict(&v).map(|p| p.label).unwrap_or(QueryMetric::Sales))
    }
}
