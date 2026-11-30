//! Self-learning: every confirmed entry is compared with MunimJi's first guess. What the owner
//! corrected is stored as a Lesson and applied at once:
//!   - intent fixes → the sentence becomes a learned k-NN example (the next similar sentence is right),
//!   - unsure words → saved as item/customer aliases (no more "Ye 'doodh' tha?").
//! Lessons live in DynamoDB (with their embedding) and are reloaded at startup, so learning
//! continues across days. Any lesson can be undone.
mod diff;

pub use diff::{compare, Diff};
use serde::Serialize;

use crate::domain::{Lesson, Spoken};
use crate::nlp::pipeline::Parser;
use crate::nlp::types::Draft;
use crate::repositories::Repos;
use crate::utils::ids::entry_id;
use crate::utils::time::ist_timestamp;

#[derive(Clone)]
pub struct LearningService {
    repos: Repos,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayStat {
    pub day: String,
    pub entries: usize,
    pub first_try_correct: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningSummary {
    pub lessons: usize,
    pub learned_sentences: usize,
    pub learned_words: usize,
    /// Share of confirmed entries that MunimJi got fully right the first time.
    pub first_try_rate: Option<f64>,
    /// Oldest day first: is MunimJi getting better?
    pub by_day: Vec<DayStat>,
    pub recent: Vec<Lesson>,
}

impl LearningService {
    pub fn new(repos: Repos) -> Self {
        Self { repos }
    }

    /// Call after a successful commit. Returns what was learned, to tell the owner ("Seekh liya: …").
    pub async fn learn_from(&self, d: &Draft, parser: &Parser) -> anyhow::Result<Option<Spoken>> {
        let Some(first) = &d.first_guess else { return Ok(None) };
        let (catalogue, customers) = (self.repos.stock.all().await?, self.repos.customers.all().await?);
        let diff = compare(first, d, &catalogue, &customers);
        let at = ist_timestamp();
        let id = entry_id(&at);
        let embedding = if diff.intent_example { Some(parser.learn(&self.repos.ctx.shop_id, &id, d.parsed.intent, &first.model_input)?) } else { None };
        for (spoken, item) in &diff.item_aliases {
            self.repos.stock.add_alias(item, spoken).await?;
        }
        if let Some((spoken, id)) = &diff.customer_alias {
            self.repos.customers.add_alias(id, spoken).await?;
        }
        let lesson = Lesson {
            id,
            at,
            transcript: d.transcript.clone(),
            model_input: first.model_input.clone(),
            guessed_intent: first.intent,
            final_intent: d.parsed.intent,
            first_try_correct: diff.first_try_correct,
            intent_example: diff.intent_example,
            item_aliases: diff.item_aliases.clone(),
            customer_alias: diff.customer_alias.clone(),
            fixes: diff.fixes.clone(),
            embedding,
        };
        self.repos.lessons.put(&lesson).await?;
        Ok(told(&diff))
    }

    /// Startup: put every stored intent lesson back into the model. Returns how many.
    pub async fn reload(&self, parser: &Parser) -> anyhow::Result<usize> {
        let mut n = 0;
        for l in self.repos.lessons.all().await? {
            if let (true, Some(v)) = (l.intent_example, l.embedding) {
                parser.remember(&self.repos.ctx.shop_id, &l.id, l.final_intent, v);
                n += 1;
            }
        }
        Ok(n)
    }

    /// Undo a lesson: the model forgets the sentence and learned aliases are removed.
    pub async fn forget(&self, id: &str, parser: &Parser) -> anyhow::Result<bool> {
        let Some(l) = self.repos.lessons.by_id(id).await? else { return Ok(false) };
        parser.forget(&self.repos.ctx.shop_id, id);
        for (spoken, item) in &l.item_aliases {
            self.repos.stock.remove_alias(item, spoken).await?;
        }
        if let Some((spoken, cid)) = &l.customer_alias {
            self.repos.customers.remove_alias(cid, spoken).await?;
        }
        self.repos.lessons.delete(id).await?;
        Ok(true)
    }

    pub async fn summary(&self, parser: &Parser) -> anyhow::Result<LearningSummary> {
        let all = self.repos.lessons.all().await?;
        let mut by_day: Vec<DayStat> = Vec::new();
        for l in all.iter().rev() {
            let day = l.at.get(..10).unwrap_or_default().to_string();
            match by_day.last_mut() {
                Some(s) if s.day == day => {
                    s.entries += 1;
                    s.first_try_correct += usize::from(l.first_try_correct);
                }
                _ => by_day.push(DayStat { day, entries: 1, first_try_correct: usize::from(l.first_try_correct) }),
            }
        }
        let correct = all.iter().filter(|l| l.first_try_correct).count();
        Ok(LearningSummary {
            lessons: all.iter().filter(|l| !l.first_try_correct).count(),
            learned_sentences: parser.learned_count(&self.repos.ctx.shop_id),
            learned_words: all.iter().map(|l| l.item_aliases.len() + usize::from(l.customer_alias.is_some())).sum(),
            first_try_rate: (!all.is_empty()).then(|| correct as f64 / all.len() as f64),
            by_day,
            recent: all.into_iter().filter(|l| !l.first_try_correct).take(50).map(|mut l| {
                l.embedding = None;
                l
            }).collect(),
        })
    }
}

/// One short line for the owner about what MunimJi just learned (nothing when nothing was learned).
fn told(diff: &Diff) -> Option<Spoken> {
    let mut parts: Vec<String> = diff.item_aliases.iter().map(|(s, i)| format!("'{s}' matlab {i}")).collect();
    let mut parts_en: Vec<String> = diff.item_aliases.iter().map(|(s, i)| format!("'{s}' means {}", crate::utils::english::item_en(i))).collect();
    if let Some((s, _)) = &diff.customer_alias {
        parts_en.push(format!("remembered the name '{s}'"));
    }
    if diff.intent_changed {
        parts_en.push("remembered what this kind of sentence means".into());
    }
    if let Some((s, _)) = &diff.customer_alias {
        parts.push(format!("'{s}' naam yaad rakha"));
    }
    if diff.intent_changed {
        parts.push("aisi baat ka matlab yaad rakha".into());
    }
    (!parts.is_empty()).then(|| {
        Spoken::new(format!("Seekh liya: {}.", parts.join(", ")), "सीख लिया, अगली बार याद रहेगा।").en(format!("Learned: {}.", parts_en.join(", ")))
    })
}
