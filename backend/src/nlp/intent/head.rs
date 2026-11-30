//! Trained intent classifier on top of sentence embeddings: multinomial logistic regression.
//! Trained offline (`cargo run --release --bin train_intent`) on thousands of labelled sentences,
//! saved as `intent_head.json` next to the model, and loaded at startup. Prediction: < 1 ms.
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::validation::parsed::Intent;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftmaxHead {
    pub labels: Vec<Intent>,
    /// weights[class][feature]
    pub weights: Vec<Vec<f32>>,
    pub bias: Vec<f32>,
    /// Embedding model this head was trained for (heads don't transfer between models).
    pub model: String,
}

pub struct TrainConfig {
    pub epochs: usize,
    pub learning_rate: f32,
    pub l2: f32,
}

impl SoftmaxHead {
    pub fn load(path: &Path) -> anyhow::Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        Ok(Some(serde_json::from_str(&std::fs::read_to_string(path)?)?))
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        std::fs::write(path, serde_json::to_string(self)?)?;
        Ok(())
    }

    /// Class probabilities; labels outside `allowed` get probability 0.
    pub fn predict(&self, x: &[f32], allowed: Option<&[Intent]>) -> Vec<(Intent, f32)> {
        let logits: Vec<f32> = self
            .weights
            .iter()
            .zip(&self.bias)
            .zip(&self.labels)
            .map(|((w, b), l)| {
                if allowed.is_some_and(|a| !a.contains(l)) {
                    f32::NEG_INFINITY
                } else {
                    w.iter().zip(x).map(|(a, b)| a * b).sum::<f32>() + b
                }
            })
            .collect();
        softmax(&logits).into_iter().zip(self.labels.iter().copied()).map(|(p, l)| (l, p)).collect()
    }

    /// Full-batch gradient descent on cross-entropy with L2, class-balanced.
    pub fn train(x: &[Vec<f32>], y: &[Intent], labels: Vec<Intent>, model: String, cfg: &TrainConfig) -> Self {
        let dim = x.first().map(Vec::len).unwrap_or(0);
        let k = labels.len();
        let idx: Vec<usize> = y.iter().map(|l| labels.iter().position(|c| c == l).expect("label in list")).collect();
        let mut counts = vec![0usize; k];
        for &c in &idx {
            counts[c] += 1;
        }
        let class_weight: Vec<f32> = counts.iter().map(|&n| if n == 0 { 0.0 } else { x.len() as f32 / (k as f32 * n as f32) }).collect();
        let mut w = vec![vec![0.0f32; dim]; k];
        let mut b = vec![0.0f32; k];
        let n = x.len() as f32;
        for _ in 0..cfg.epochs {
            let mut gw = vec![vec![0.0f32; dim]; k];
            let mut gb = vec![0.0f32; k];
            for (xi, &ci) in x.iter().zip(&idx) {
                let logits: Vec<f32> = w.iter().zip(&b).map(|(wc, bc)| wc.iter().zip(xi).map(|(a, c)| a * c).sum::<f32>() + bc).collect();
                let p = softmax(&logits);
                let cw = class_weight[ci];
                for c in 0..k {
                    let g = cw * (p[c] - if c == ci { 1.0 } else { 0.0 });
                    if g == 0.0 {
                        continue;
                    }
                    gb[c] += g;
                    for (gwc, xv) in gw[c].iter_mut().zip(xi) {
                        *gwc += g * xv;
                    }
                }
            }
            for c in 0..k {
                b[c] -= cfg.learning_rate * gb[c] / n;
                for (wv, gv) in w[c].iter_mut().zip(&gw[c]) {
                    *wv -= cfg.learning_rate * (gv / n + cfg.l2 * *wv);
                }
            }
        }
        Self { labels, weights: w, bias: b, model }
    }
}

fn softmax(logits: &[f32]) -> Vec<f32> {
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|l| if l.is_finite() { (l - max).exp() } else { 0.0 }).collect();
    let sum: f32 = exps.iter().sum::<f32>().max(1e-12);
    exps.into_iter().map(|e| e / sum).collect()
}
