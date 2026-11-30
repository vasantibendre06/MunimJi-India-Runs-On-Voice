//! What MunimJi learned from one confirmed entry: its first guess vs what the owner confirmed.
use serde::{Deserialize, Serialize};

use crate::validation::parsed::Intent;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lesson {
    /// Sortable id (time-based), also the sort key.
    pub id: String,
    pub at: String,
    pub transcript: String,
    /// The delexicalised sentence the intent model saw ("व्यक्ति ko संख्या diya").
    pub model_input: String,
    pub guessed_intent: Intent,
    pub final_intent: Intent,
    /// The first guess was fully right (intent, items, quantities, customer, amount).
    pub first_try_correct: bool,
    /// Owner changed the intent, or picked it from a question → the sentence is a new example.
    pub intent_example: bool,
    /// Spoken word → catalogue item learned ("heyar kalar" → "hair color").
    #[serde(default)]
    pub item_aliases: Vec<(String, String)>,
    /// Spoken name → customer id learned.
    #[serde(default)]
    pub customer_alias: Option<(String, String)>,
    /// What changed, for the owner to read ("Bikri, Maal aaya nahi").
    #[serde(default)]
    pub fixes: Vec<String>,
    /// Embedding of `model_input` (only when `intent_example`), so restarts don't re-embed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedding: Option<Vec<f32>>,
}
