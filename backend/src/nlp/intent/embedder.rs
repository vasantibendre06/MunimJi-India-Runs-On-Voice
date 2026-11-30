//! Sentence embeddings from the local model (multilingual-e5-small, int8 ONNX). No network, no API cost.
//! e5 convention: prefix "query: ", mean-pool the last hidden state over real tokens, L2-normalise.
use std::path::Path;
use std::sync::Mutex;

use anyhow::{anyhow, Context};
use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;
use tokenizers::Tokenizer;

pub type Embedding = Vec<f32>;

/// Sentences kept in the embedding cache (~3 KB each).
const CACHE_SIZE: usize = 2000;

pub struct Embedder {
    /// `Session::run` needs `&mut`; one shop's traffic is easily served by one session.
    session: Mutex<Session>,
    /// Recent sentences → vectors. The model is deterministic, so a hit returns exactly what the
    /// model would (re-reads after a choice, repeated phrasings, the daily "sab theek").
    cache: Mutex<std::collections::HashMap<String, Embedding>>,
    tokenizer: Tokenizer,
    needs_token_type_ids: bool,
    _env: Environment,
}

impl Embedder {
    /// Loads `model.onnx` and `tokenizer.json` from `dir`. One intra-op thread keeps RAM spikes small.
    pub fn load(dir: &Path) -> anyhow::Result<Self> {
        let env = ort::init().with_name("munimji").build().map_err(|e| anyhow!("onnx runtime init: {e}"))?;
        let builder = Session::builder(&env).map_err(|e| anyhow!("session builder: {e}"))?;
        let mut builder = builder.with_intra_threads(1).map_err(|e| anyhow!("intra threads: {e}"))?;
        let session = builder.commit_from_file(dir.join("model.onnx")).map_err(|e| anyhow!("load model from {}: {e}", dir.display()))?;
        let needs_token_type_ids = session.inputs().iter().any(|i| i.name() == "token_type_ids");
        let tokenizer = Tokenizer::from_file(dir.join("tokenizer.json")).map_err(|e| anyhow!("load tokenizer: {e}"))?;
        Ok(Self { session: Mutex::new(session), cache: Mutex::default(), tokenizer, needs_token_type_ids, _env: env })
    }

    pub fn embed(&self, text: &str) -> anyhow::Result<Embedding> {
        if let Some(v) = self.cache.lock().ok().and_then(|c| c.get(text).cloned()) {
            return Ok(v);
        }
        let v = self.embed_uncached(text)?;
        if let Ok(mut c) = self.cache.lock() {
            if c.len() >= CACHE_SIZE {
                c.clear(); // simple bound; refills within minutes of normal use
            }
            c.insert(text.to_string(), v.clone());
        }
        Ok(v)
    }

    fn embed_uncached(&self, text: &str) -> anyhow::Result<Embedding> {
        let enc = self.tokenizer.encode(format!("query: {text}"), true).map_err(|e| anyhow!("tokenize: {e}"))?;
        let ids: Vec<i64> = enc.get_ids().iter().map(|&x| i64::from(x)).collect();
        let mask: Vec<i64> = enc.get_attention_mask().iter().map(|&x| i64::from(x)).collect();
        let len = ids.len();
        let shape = [1_usize, len];

        let mut session = self.session.lock().map_err(|_| anyhow!("model session poisoned"))?;
        let input_ids = Tensor::from_array((shape, ids)).context("input_ids tensor")?;
        let attention = Tensor::from_array((shape, mask.clone())).context("attention_mask tensor")?;
        let outputs = if self.needs_token_type_ids {
            let types = Tensor::from_array((shape, vec![0_i64; len])).context("token_type_ids tensor")?;
            session.run(ort::inputs!["input_ids" => input_ids, "attention_mask" => attention, "token_type_ids" => types])
        } else {
            session.run(ort::inputs!["input_ids" => input_ids, "attention_mask" => attention])
        }
        .map_err(|e| anyhow!("model run: {e}"))?;

        let (out_shape, data) = outputs[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("read output: {e}"))?;
        let hidden = *out_shape.last().ok_or_else(|| anyhow!("unexpected output shape"))? as usize;
        Ok(mean_pool_normalise(data, &mask, hidden))
    }
}

/// Average token vectors where mask = 1, then scale to unit length (so dot product = cosine).
fn mean_pool_normalise(data: &[f32], mask: &[i64], hidden: usize) -> Embedding {
    let mut v = vec![0.0_f32; hidden];
    let mut count = 0.0_f32;
    for (t, &m) in mask.iter().enumerate() {
        if m == 0 {
            continue;
        }
        count += 1.0;
        for (acc, x) in v.iter_mut().zip(&data[t * hidden..(t + 1) * hidden]) {
            *acc += x;
        }
    }
    let count = count.max(1.0);
    v.iter_mut().for_each(|x| *x /= count);
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    v.iter_mut().for_each(|x| *x /= norm);
    v
}

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
