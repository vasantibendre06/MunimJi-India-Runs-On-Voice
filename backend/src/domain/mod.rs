//! Domain records as services see them (no DynamoDB keys).
//! Spec §6 → records: customers → Customer, entries + entry_items → Entry (items embedded),
//! stock → StockItem, reminders → Reminder, plus Payment for the simulated UPI inbox.
mod auth;
mod bill;
mod lesson;
mod records;
mod spoken;

pub use auth::*;
pub use bill::*;
pub use lesson::Lesson;
pub use records::*;
pub use spoken::Spoken;
