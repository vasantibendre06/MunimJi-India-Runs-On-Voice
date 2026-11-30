//! Speech → structure. Converts a transcript into a `Draft` (spec §5 `ParsedUtterance` + display data);
//! never computes totals, never writes.
//! Flow: normalizer → slots (closed vocab) → resolver (catalogue) → delexicalize → intent model →
//! pipeline (fields, questions, read-back) → followup (answers / corrections / choices).
pub mod delexicalize;
pub mod extract;
pub mod followup;
pub mod intent;
pub mod naming;
pub mod normalizer;
pub mod pipeline;
pub mod pricing;
pub mod questions;
pub mod readback;
pub mod resolver;
pub mod slots;
pub mod types;
pub mod vocab;
