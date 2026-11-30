//! Single-table key design. Every record lives in one partition per shop.
//!
//! | PK            | SK                  | record                                   |
//! |---------------|---------------------|------------------------------------------|
//! | SHOP#<shop>   | CUSTOMER#<id>       | Customer                                 |
//! | SHOP#<shop>   | ITEM#<item>         | StockItem                                |
//! | SHOP#<shop>   | ENTRY#<entryId>     | Entry (items embedded, id sorts by time) |
//! | SHOP#<shop>   | IDEMP#<key>         | idempotency guard → entryId              |
//! | SHOP#<shop>   | REMINDER#<id>       | Reminder                                 |
//! | SHOP#<shop>   | PAYMENT#<txnId>     | Payment (UPI inbox)                      |
//! | SHOP#<shop>   | BILL#<billNo>       | Bill (one per sale)                      |
//! | SHOP#<shop>   | COUNTER#<name>      | atomic counter (bill numbers)            |
//! | SHOP#<shop>   | RATE#<item>#<at>    | RateChange (rate history, kept forever)  |
//! | SHOP#<shop>   | LESSON#<id>         | Lesson (self-learning from corrections)  |
//!
//! GSI1 (a customer's ledger): GSI1PK = SHOP#<shop>#CUST#<customerId>, GSI1SK = ENTRY#<entryId>

pub const CUSTOMER: &str = "CUSTOMER#";
pub const ITEM: &str = "ITEM#";
pub const ENTRY: &str = "ENTRY#";
pub const IDEMPOTENCY: &str = "IDEMP#";
pub const REMINDER: &str = "REMINDER#";
pub const PAYMENT: &str = "PAYMENT#";
pub const BILL: &str = "BILL#";
pub const COUNTER: &str = "COUNTER#";
pub const RATE: &str = "RATE#";
pub const LESSON: &str = "LESSON#";
/// The shop's profile (owner, shop name, address, type) — one record per shop partition.
pub const PROFILE: &str = "PROFILE";

/// Sign-in records live in one partition, outside every shop:
/// | AUTH | PHONE#<mobile>   | User (mobile → its shop)       |
/// | AUTH | OTP#<mobile>     | OtpChallenge (latest code)     |
/// | AUTH | SESSION#<token>  | Session (signed-in device)     |
pub const AUTH_PK: &str = "AUTH";
pub const PHONE: &str = "PHONE#";
pub const OTP: &str = "OTP#";
pub const SESSION: &str = "SESSION#";

pub const GSI1: &str = "GSI1";

pub fn shop_pk(shop_id: &str) -> String {
    format!("SHOP#{shop_id}")
}

pub fn customer_gsi1_pk(shop_id: &str, customer_id: &str) -> String {
    format!("SHOP#{shop_id}#CUST#{customer_id}")
}

pub fn sk(prefix: &str, id: &str) -> String {
    format!("{prefix}{id}")
}
