use serde::{Deserialize, Serialize};

/// A message for the owner, in each app language:
/// `show` Hinglish (screen), `say` Hindi/Devanagari (screen + voice), `en` English (screen + voice).
/// The app picks the one for its language; a message without `en` falls back to `show`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spoken {
    pub show: String,
    pub say: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub en: Option<String>,
}

impl Spoken {
    pub fn new(show: impl Into<String>, say: impl Into<String>) -> Self {
        Self { show: show.into(), say: say.into(), en: None }
    }

    /// The English version: `Spoken::new("Likh liya.", "लिख लिया।").en("Saved.")`.
    pub fn en(mut self, en: impl Into<String>) -> Self {
        self.en = Some(en.into());
        self
    }
}
