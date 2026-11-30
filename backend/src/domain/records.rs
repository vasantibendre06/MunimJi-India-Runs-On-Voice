use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Kg,
    G,
    L,
    Ml,
    Pcs,
    Pack,
    /// 12 pieces — fruit and eggs are priced "per dozen".
    Dozen,
}

/// What kind of amount a unit measures. Prices convert freely inside one measure (g ↔ kg);
/// across measures they need extra knowledge (a packet item sold by weight uses its loose rate).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// Solids by weight: g, kg (paav, aadha kilo).
    Weight,
    /// Liquids: ml, litre.
    Volume,
    /// Countable: piece (dozen = 12).
    Count,
    /// Packaged: packet, box, strip, bottle.
    Pack,
}

impl Unit {
    pub fn measure(self) -> Measure {
        match self {
            Unit::Kg | Unit::G => Measure::Weight,
            Unit::L | Unit::Ml => Measure::Volume,
            Unit::Pcs | Unit::Dozen => Measure::Count,
            Unit::Pack => Measure::Pack,
        }
    }

    /// The unit a loose (weight/volume) rate is quoted per: ₹/kg or ₹/litre.
    pub fn base(self) -> Unit {
        match self {
            Unit::Kg | Unit::G => Unit::Kg,
            Unit::L | Unit::Ml => Unit::L,
            u => u,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Unit::Kg => "kg",
            Unit::G => "g",
            Unit::L => "l",
            Unit::Ml => "ml",
            Unit::Pcs => "pcs",
            Unit::Pack => "pack",
            Unit::Dozen => "dozen",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaymentMethod {
    Upi,
    Cash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    UpiVerified,
    OwnerEntered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryType {
    Sale,
    Expense,
    Restock,
    Settlement,
    Reversal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CreditStatus {
    Paid,
    Credit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Customer {
    pub id: String,
    pub name: String,
    pub name_hi: Option<String>,
    pub phone: Option<String>,
    pub created_at: String,
    /// Other names the owner uses for this customer (learned from corrections).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryItem {
    pub name: String,
    pub quantity: Option<f64>,
    pub unit: Option<Unit>,
    /// Rate per stock unit at the time of the sale (snapshot; later rate changes don't alter old bills).
    #[serde(default)]
    pub rate: Option<f64>,
    /// quantity × rate, when both are known.
    #[serde(default)]
    pub line_total: Option<f64>,
    /// The unit `rate` is per (kg, packet, dozen…) — printed on the bill as "₹45/kg".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_unit: Option<Unit>,
}

impl EntryItem {
    pub fn new(name: impl Into<String>, quantity: Option<f64>, unit: Option<Unit>) -> Self {
        Self { name: name.into(), quantity, unit, rate: None, line_total: None, rate_unit: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Sortable id: IST "yyyymmddThhmmss" + millis + sequence + "-" + random. Doubles as sort key.
    pub id: String,
    #[serde(rename = "type")]
    pub kind: EntryType,
    pub payment_method: Option<PaymentMethod>,
    pub amount: Option<f64>,
    pub credit_status: Option<CreditStatus>,
    pub customer_id: Option<String>,
    pub supplier: Option<String>,
    pub source: Source,
    pub idempotency_key: Option<String>,
    pub reversed_by: Option<String>,
    pub reverses: Option<String>,
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<EntryItem>,
    /// Bill issued for this sale, if any.
    #[serde(default)]
    pub bill_no: Option<String>,
    /// IST wall-clock time, "YYYY-MM-DD HH:MM:SS".
    pub created_at: String,
}

impl Entry {
    /// Counts in totals unless reversed, or itself a reversal.
    pub fn is_active(&self) -> bool {
        self.reversed_by.is_none() && self.kind != EntryType::Reversal
    }

    /// A blank owner-entered sale at `created_at`; callers override fields.
    pub fn blank(id: String, created_at: String) -> Self {
        Self {
            id,
            kind: EntryType::Sale,
            payment_method: None,
            amount: None,
            credit_status: None,
            customer_id: None,
            supplier: None,
            source: Source::OwnerEntered,
            idempotency_key: None,
            reversed_by: None,
            reverses: None,
            note: None,
            items: Vec::new(),
            bill_no: None,
            created_at,
        }
    }
}

/// One product the shop sells. A product with types is several StockItems sharing a `family`:
/// "basmati chawal" and "tukda chawal" both have family "chawal". Stock and rate are per type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockItem {
    /// Unique name, e.g. "basmati chawal" (or just "namak" for a product with one type).
    pub item: String,
    pub name_hi: Option<String>,
    /// Other words for this exact type ("basmati", "basmati rice").
    #[serde(default)]
    pub aliases: Vec<String>,
    pub quantity: f64,
    pub unit: Unit,
    pub avg_daily_use: f64,
    /// Rough typical price (seed data), used only for the "5× usual price" sanity check when no rate.
    pub usual_price: Option<f64>,
    /// Product family when it has types ("chawal"); `None` for single-type products.
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub family_hi: Option<String>,
    /// Words for the family as a whole ("rice", "चावल").
    #[serde(default)]
    pub family_aliases: Vec<String>,
    /// Short type label for questions/buttons ("Basmati").
    #[serde(default)]
    pub variant: Option<String>,
    /// Owner-set selling rate per `unit` (₹/kg, ₹/pack…).
    #[serde(default)]
    pub rate: Option<f64>,
    /// Day the rate was last set or confirmed ("YYYY-MM-DD").
    #[serde(default)]
    pub rate_on: Option<String>,
    /// Packet items also sold loose ("40 gram namak"): price per `loose_unit` (₹/kg or ₹/litre).
    /// Asked once when first sold loose, then remembered (and updatable like any rate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose_unit: Option<Unit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose_rate_on: Option<String>,
}

impl StockItem {
    pub fn new(item: impl Into<String>, unit: Unit) -> Self {
        Self {
            item: item.into(), name_hi: None, aliases: vec![], quantity: 0.0, unit, avg_daily_use: 0.0, usual_price: None,
            family: None, family_hi: None, family_aliases: vec![], variant: None, rate: None, rate_on: None,
            loose_rate: None, loose_unit: None, loose_rate_on: None,
        }
    }

    /// The word owners use for the product as a whole ("chawal" for "basmati chawal").
    pub fn family_name(&self) -> &str {
        self.family.as_deref().unwrap_or(&self.item)
    }
}

/// A rate change, kept forever (rate history). PK=SHOP, SK=RATE#<item>#<on>#<seq>.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateChange {
    pub item: String,
    pub rate: f64,
    pub unit: Unit,
    pub previous: Option<f64>,
    pub on: String,
    pub at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReminderKind {
    Udhaar,
    Stock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReminderStatus {
    Pending,
    Sent,
    Dismissed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub kind: ReminderKind,
    pub remind_on: Option<String>,
    pub stock_below: Option<f64>,
    pub item: Option<String>,
    pub customer_id: Option<String>,
    pub amount: Option<f64>,
    pub status: ReminderStatus,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaymentStatus {
    Pending,
    Tagged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub txn_id: String,
    pub amount: f64,
    pub payer_vpa: Option<String>,
    pub status: PaymentStatus,
    pub entry_id: Option<String>,
    pub created_at: String,
}
