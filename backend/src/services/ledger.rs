//! The only write path. Turns a confirmed utterance into one atomic DynamoDB transaction:
//! idempotency guard (op #0) + entry + stock moves + UPI payment tag (+ new customer when needed).
use serde::Serialize;

use super::stock::{StockAlert, StockLine, StockService};
use super::udhaar::UdhaarService;
use crate::domain::{Bill, BillStatus, CreditStatus, Customer, Entry, EntryItem, EntryType, PaymentMethod, RateChange, Reminder, ReminderKind, ReminderStatus, Source, Spoken, Unit};
use crate::error::{AppError, AppResult};
use crate::repositories::{Repos, TxError, WriteOp};
use crate::utils::format::{rupees, rupees_hi};
use crate::utils::ids::{customer_id, entry_id, reminder_id};
use crate::utils::time::{ist_day, ist_timestamp};
use crate::utils::units::to_stock_unit;
use crate::validation::commit::CommitRequest;
use crate::validation::parsed::{Intent, ParsedUtterance};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CommitStatus {
    Saved,
    Duplicate,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    pub status: CommitStatus,
    pub entry_id: Option<String>,
    /// Bill issued with this sale (sales and udhaar only).
    pub bill_no: Option<String>,
    pub message: Spoken,
    pub alerts: Vec<StockAlert>,
}

/// What to write, and what to say afterwards.
struct Plan {
    ops: Vec<WriteOp>,
    entry_id: Option<String>,
    bill_no: Option<String>,
    message: Spoken,
    /// For settlements: say the new balance after the write.
    balance_of: Option<(String, String, String)>, // (customer_id, name, name_hi)
}

fn saved() -> Spoken {
    Spoken::new("Likh liya.", "लिख लिया।").en("Saved.")
}
fn duplicate() -> Spoken {
    Spoken::new("Ye pehle hi likha hua hai.", "ये पहले ही लिखा हुआ है।").en("This is already saved.")
}

/// Server-side guard: the NLP layer asks for these fields before the card is shown.
fn assert_complete(p: &ParsedUtterance) -> AppResult<()> {
    let need = |ok: bool, field: &str| {
        if ok {
            Ok(())
        } else {
            Err(AppError::bad_request(
                "missing_field",
                format!("{:?} needs {field}", p.intent),
                Some(Spoken::new("Kuch adhoora hai. Dobara boliye.", "कुछ अधूरा है। दोबारा बोलिए।").en("Something is incomplete. Please say it again.")),
            ))
        }
    };
    match p.intent {
        Intent::LogSale => {
            need(p.amount.is_some(), "amount")?;
            need(p.payment_method.is_some(), "payment_method")
        }
        Intent::LogUdhaar => {
            need(p.amount.is_some(), "amount")?;
            need(p.customer.is_some(), "customer")
        }
        Intent::SettleUdhaar => {
            need(p.amount.is_some(), "amount")?;
            need(p.customer.is_some(), "customer")?;
            need(p.payment_method.is_some(), "payment_method")
        }
        Intent::LogExpense => need(p.amount.is_some(), "amount"),
        Intent::LogRestock => {
            need(!p.items.is_empty(), "items")?;
            need(p.amount.is_some(), "amount")
        }
        Intent::SetStock => need(!p.items.is_empty(), "items"),
        Intent::SetRate => need(p.items.iter().any(|i| i.rate.is_some()), "rate"),
        Intent::SetReminder => need(p.reminder.is_some(), "reminder"),
        Intent::CorrectLast => Ok(()),
        Intent::Query | Intent::Unknown => Err(AppError::bad_request("not_writable", format!("{:?} does not write anything", p.intent), None)),
    }
}

#[derive(Clone)]
pub struct LedgerService {
    repos: Repos,
    stock: StockService,
    udhaar: UdhaarService,
}

impl LedgerService {
    pub fn new(repos: Repos, stock: StockService, udhaar: UdhaarService) -> Self {
        Self { repos, stock, udhaar }
    }

    /// Save a confirmed utterance. Idempotent on the request key, or on the UPI txnId when tagging.
    pub async fn commit(&self, req: &CommitRequest) -> AppResult<CommitResult> {
        assert_complete(&req.parsed)?;
        let key = match &req.context.pending_txn_id {
            Some(txn) => format!("upi:{txn}"),
            None => req.idempotency_key.clone(),
        };
        if let Some(existing) = self.repos.entries.entry_id_for_key(&key).await? {
            return Ok(CommitResult { status: CommitStatus::Duplicate, entry_id: Some(existing), bill_no: None, message: duplicate(), alerts: vec![] });
        }
        let plan = self.plan(req, &key, ist_timestamp()).await?;
        let mut result = self.execute(plan, &key).await?;
        if result.status == CommitStatus::Saved {
            if matches!(req.parsed.intent, Intent::LogSale | Intent::LogUdhaar | Intent::CorrectLast) {
                self.stock.recompute_averages().await?;
            }
            result.alerts = self.stock.alerts().await?;
        }
        Ok(result)
    }

    /// Reverse a specific entry from the ledger screen.
    pub async fn reverse(&self, entry_id: &str, idempotency_key: &str) -> AppResult<CommitResult> {
        let plan = self.plan_reversal(ist_timestamp(), Some(entry_id)).await?;
        let result = self.execute(plan, idempotency_key).await?;
        if result.status == CommitStatus::Saved {
            self.stock.recompute_averages().await?;
        }
        Ok(result)
    }

    async fn resolve_customer(&self, p: &ParsedUtterance, name_hi: Option<&str>) -> anyhow::Result<(Option<String>, Vec<WriteOp>)> {
        let Some(c) = &p.customer else { return Ok((None, vec![])) };
        if let Some(id) = &c.id {
            return Ok((Some(id.clone()), vec![]));
        }
        let Some(name) = c.name_spoken.as_deref().map(str::trim).filter(|n| !n.is_empty()) else { return Ok((None, vec![])) };
        if let Some(existing) = self.repos.customers.by_name(name).await? {
            return Ok((Some(existing.id), vec![]));
        }
        let new = Customer { id: customer_id(name), name: name.into(), name_hi: name_hi.map(Into::into), phone: None, created_at: ist_timestamp(), aliases: vec![] };
        Ok((Some(new.id.clone()), vec![self.repos.customers.put_op(&new)?]))
    }

    fn lines(req: &CommitRequest) -> Vec<StockLine> {
        req.parsed
            .items
            .iter()
            // New types are created (with their opening stock) by `new_type_ops`, not moved here.
            .filter(|it| !req.context.new_types.contains_key(&it.name))
            .map(|it| StockLine { name: it.name.clone(), name_hi: req.context.item_names_hi.get(&it.name).cloned(), quantity: it.quantity, unit: it.unit })
            .collect()
    }

    async fn plan(&self, req: &CommitRequest, key: &str, now: String) -> AppResult<Plan> {
        let p = &req.parsed;
        let lines = Self::lines(req);
        let (cid, mut ops) = self.resolve_customer(p, req.context.customer_name_hi.as_deref()).await?;
        ops.extend(self.new_type_ops(req, &now).await?);
        let items = self.priced_items(req).await?;
        let mut e = Entry::blank(entry_id(&now), now.clone());
        e.customer_id = cid.clone();
        e.idempotency_key = Some(key.to_string());
        e.note = req.context.note.clone();
        e.source = p.source;

        let message = match p.intent {
            Intent::LogSale | Intent::LogUdhaar => {
                let credit = p.intent == Intent::LogUdhaar;
                e.payment_method = if credit { None } else { p.payment_method };
                e.amount = p.amount;
                e.credit_status = Some(if credit { CreditStatus::Credit } else { CreditStatus::Paid });
                e.items = items;
                let bill = self.issue_bill(&e, req).await?;
                e.bill_no = Some(bill.bill_no.clone());
                ops.push(self.repos.entries.put_op(&e)?);
                ops.push(self.repos.bills.put_op(&bill)?);
                // Stock move + any rate the owner just told, one update per item.
                let today = ist_day(0);
                ops.extend(self.stock.plan_adjust_with_rates(&lines, -1.0, false, &req.context.new_rates, &today).await?);
                let moved: std::collections::HashSet<String> = lines.iter().filter(|l| l.quantity.is_some()).map(|l| l.name.clone()).collect();
                if let Some(txn) = &req.context.pending_txn_id {
                    ops.push(self.repos.payments.mark_tagged_op(txn, &e.id)?);
                }
                ops.extend(self.rate_ops(&req.context.new_rates, &now, &moved).await?);
                ops.extend(self.loose_rate_ops(&req.context.new_loose_rates, &now).await?);
                saved()
            }
            Intent::SettleUdhaar => {
                e.kind = EntryType::Settlement;
                e.payment_method = p.payment_method;
                e.amount = p.amount;
                ops.push(self.repos.entries.put_op(&e)?);
                let name = p.customer.as_ref().and_then(|c| c.name_spoken.clone()).unwrap_or_default();
                let name_hi = req.context.customer_name_hi.clone().unwrap_or_else(|| name.clone());
                return Ok(Plan { ops, entry_id: Some(e.id), bill_no: None, message: saved(), balance_of: cid.map(|id| (id, name, name_hi)) });
            }
            Intent::LogExpense => {
                e.kind = EntryType::Expense;
                e.payment_method = p.payment_method;
                e.amount = p.amount;
                e.items = items;
                ops.push(self.repos.entries.put_op(&e)?);
                Spoken::new("Kharcha likh liya.", "खर्चा लिख लिया।").en("Expense saved.")
            }
            Intent::LogRestock => {
                e.kind = EntryType::Restock;
                e.payment_method = p.payment_method;
                e.amount = p.amount;
                e.supplier = p.supplier.clone();
                e.items = items;
                ops.push(self.repos.entries.put_op(&e)?);
                ops.extend(self.stock.plan_adjust(&lines, 1.0, true).await?);
                Spoken::new("Stock aur kharcha dono likh liye.", "स्टॉक और खर्चा दोनों लिख लिए।").en("Stock and expense both saved.")
            }
            Intent::SetRate => {
                let rates: std::collections::HashMap<String, f64> = p.items.iter().filter_map(|i| i.rate.map(|r| (i.name.clone(), r))).collect();
                let mut words = Vec::new();
                let mut words_hi = Vec::new();
                let mut words_en = Vec::new();
                for (item, rate) in &rates {
                    let unit = self.repos.stock.by_item(item).await?.map(|s| format!("/{}", s.unit.as_str())).unwrap_or_default();
                    words.push(format!("{item} {}{unit}", rupees(*rate)));
                    words_en.push(format!("{} {}{unit}", crate::utils::english::item_en(item), rupees(*rate)));
                    words_hi.push(format!("{} {}", req.context.item_names_hi.get(item).cloned().unwrap_or_else(|| item.clone()), rupees_hi(*rate)));
                }
                ops.extend(self.rate_ops(&rates, &now, &std::collections::HashSet::new()).await?);
                return Ok(Plan {
                    ops, entry_id: None, bill_no: None, balance_of: None,
                    message: Spoken::new(format!("Rate likh liya: {}.", words.join(", ")), format!("रेट लिख लिया: {}।", words_hi.join(", "))).en(format!("Rate saved: {}.", words_en.join(", "))),
                });
            }
            Intent::SetStock => {
                ops.extend(self.stock.plan_set(&lines).await?);
                return Ok(Plan { ops, entry_id: None, bill_no: None, message: Spoken::new("Stock update kar diya.", "स्टॉक अपडेट कर दिया।").en("Stock updated."), balance_of: None });
            }
            Intent::SetReminder => {
                let r = p.reminder.clone().expect("checked by assert_complete");
                let (kind, message) = match &r.item {
                    Some(item) => {
                        let label = req.context.item_names_hi.get(item).cloned().unwrap_or_else(|| item.clone());
                        (ReminderKind::Stock, Spoken::new(format!("Theek hai, {item} kam hone par bataunga."), format!("ठीक है, {label} कम होने पर बताऊँगा।")).en(format!("OK, I'll tell you when {} runs low.", crate::utils::english::item_en(item))))
                    }
                    None => (ReminderKind::Udhaar, Spoken::new("Theek hai, yaad dila dunga.", "ठीक है, याद दिला दूँगा।").en("OK, I'll remind you.")),
                };
                let reminder = Reminder {
                    id: reminder_id(),
                    kind,
                    remind_on: if kind == ReminderKind::Udhaar { r.remind_on } else { None },
                    stock_below: if kind == ReminderKind::Stock { r.stock_below } else { None },
                    item: r.item,
                    customer_id: if kind == ReminderKind::Udhaar { cid.or(r.customer_id) } else { None },
                    amount: if kind == ReminderKind::Udhaar { p.amount } else { None },
                    status: ReminderStatus::Pending,
                    created_at: now,
                };
                ops.push(self.repos.reminders.put_op(&reminder)?);
                return Ok(Plan { ops, entry_id: None, bill_no: None, message, balance_of: None });
            }
            Intent::CorrectLast => return self.plan_reversal(now, None).await,
            Intent::Query | Intent::Unknown => unreachable!("rejected by assert_complete"),
        };
        let bill_no = e.bill_no.clone();
        Ok(Plan { ops, entry_id: Some(e.id), bill_no, message, balance_of: None })
    }

    /// Entry lines with the rate snapshot and line total (quantity in stock unit × rate).
    async fn priced_items(&self, req: &CommitRequest) -> anyhow::Result<Vec<EntryItem>> {
        let mut out = Vec::new();
        for i in &req.parsed.items {
            let mut line = EntryItem::new(i.name.clone(), i.quantity, i.unit);
            let stock = self.repos.stock.by_item(&i.name).await?;
            line.rate = if i.loose {
                req.context.new_loose_rates.get(&i.name).map(|r| r.0).or(i.rate).or(stock.as_ref().and_then(|s| s.loose_rate))
            } else {
                req.context.new_rates.get(&i.name).copied().or(i.rate).or(stock.as_ref().and_then(|s| s.rate))
            };
            // Quantity in the unit the rate is per (kg for loose namak; the stock unit otherwise).
            line.rate_unit = i.rate_unit.or(stock.as_ref().map(|s| if i.loose { s.loose_unit.unwrap_or(crate::domain::Unit::Kg) } else { s.unit }));
            let qty = match (i.rate_unit, &stock) {
                (Some(ru), _) => to_stock_unit(i.quantity, i.unit, ru),
                (None, Some(s)) => to_stock_unit(i.quantity, i.unit, s.unit),
                (None, None) => i.quantity,
            };
            line.line_total = match (qty, line.rate) {
                (Some(q), Some(r)) => Some((q * r * 100.0).round() / 100.0),
                _ => None,
            };
            out.push(line);
        }
        Ok(out)
    }

    /// Create product types first spoken in this entry ("shahnai chawal" under "chawal"), copying the
    /// family's names/unit from an existing type; rate (if told) and its history row included.
    async fn new_type_ops(&self, req: &CommitRequest, now: &str) -> anyhow::Result<Vec<WriteOp>> {
        let today = ist_day(0);
        let mut ops = Vec::new();
        if req.context.new_types.is_empty() {
            return Ok(ops);
        }
        let catalogue = self.repos.stock.all().await?;
        for (item, family) in &req.context.new_types {
            if catalogue.iter().any(|s| &s.item == item) {
                continue;
            }
            // The family's existing types, or the single product it was said with ("good day" + biscuit).
            let Some(member) = catalogue.iter().find(|s| s.family_name() == family.as_str()) else { continue };
            let mut s = crate::domain::StockItem::new(item.clone(), member.unit);
            s.name_hi = req.context.item_names_hi.get(item).cloned();
            s.family = Some(family.clone());
            s.family_hi = member.family_hi.clone().or(member.name_hi.clone());
            s.family_aliases = if member.family.is_some() { member.family_aliases.clone() } else { member.aliases.clone() };
            let label = item.trim_end_matches(family.as_str()).trim();
            s.variant = Some(label.chars().next().map(|c| c.to_uppercase().chain(label.chars().skip(1)).collect()).unwrap_or_default());
            s.aliases = vec![label.to_string()];
            // Restocking a new type brings its opening stock.
            if req.parsed.intent == Intent::LogRestock {
                s.quantity = req.parsed.items.iter().find(|i| &i.name == item).and_then(|i| crate::utils::units::to_stock_unit(i.quantity, i.unit, member.unit)).unwrap_or(0.0);
            }
            if let Some(rate) = req.context.new_rates.get(item) {
                s.rate = Some(*rate);
                s.rate_on = Some(today.clone());
                ops.push(self.repos.rates.put_op(&RateChange { item: item.clone(), rate: *rate, unit: member.unit, previous: None, on: today.clone(), at: now.to_string() })?);
            }
            ops.push(self.repos.stock.put_op(&s)?);
        }
        Ok(ops)
    }

    /// Loose prices ("namak khula ₹20/kg"): stock record + a history row under "<item> khula".
    async fn loose_rate_ops(&self, rates: &std::collections::HashMap<String, (f64, Unit)>, now: &str) -> anyhow::Result<Vec<WriteOp>> {
        let today = ist_day(0);
        let mut ops = Vec::new();
        for (item, (rate, unit)) in rates {
            let Some(stock) = self.repos.stock.by_item(item).await? else { continue };
            ops.push(self.repos.stock.set_loose_rate_op(item, *rate, *unit, &today)?);
            if stock.loose_rate != Some(*rate) {
                ops.push(self.repos.rates.put_op(&RateChange { item: format!("{item} khula"), rate: *rate, unit: *unit, previous: stock.loose_rate, on: today.clone(), at: now.to_string() })?);
            }
        }
        Ok(ops)
    }

    /// Save rates (stock record + history row). Unchanged rates only refresh the date.
    /// `already_set`: items whose rate was written together with their stock move.
    async fn rate_ops(&self, rates: &std::collections::HashMap<String, f64>, now: &str, already_set: &std::collections::HashSet<String>) -> anyhow::Result<Vec<WriteOp>> {
        let today = ist_day(0);
        let mut ops = Vec::new();
        for (item, rate) in rates {
            let Some(stock) = self.repos.stock.by_item(item).await? else { continue };
            if !already_set.contains(item) {
                ops.push(self.repos.stock.set_rate_op(item, *rate, &today)?);
            }
            if stock.rate != Some(*rate) {
                ops.push(self.repos.rates.put_op(&RateChange { item: item.clone(), rate: *rate, unit: stock.unit, previous: stock.rate, on: today.clone(), at: now.to_string() })?);
            }
        }
        Ok(ops)
    }

    /// The bill for a sale: quantities + total; udhaar bills also show what was owed before and after.
    async fn issue_bill(&self, e: &Entry, req: &CommitRequest) -> anyhow::Result<Bill> {
        let customer = match &e.customer_id {
            Some(id) => self.repos.customers.by_id(id).await?,
            None => None,
        };
        let customer_name = customer.as_ref().map(|c| c.name.clone()).or_else(|| req.parsed.customer.as_ref().and_then(|c| c.name_spoken.clone()));
        let total = e.amount.unwrap_or(0.0);
        let (status, previous_balance, total_owed) = match (e.credit_status, e.payment_method) {
            (Some(CreditStatus::Credit), _) => {
                let prev = match &e.customer_id {
                    Some(id) => self.udhaar.balance(id).await?,
                    None => 0.0,
                };
                (BillStatus::Udhaar, Some(prev), Some(prev + total))
            }
            (_, Some(PaymentMethod::Upi)) => (BillStatus::PaidUpi, None, None),
            _ => (BillStatus::PaidCash, None, None),
        };
        let mut subtotal = e.items.iter().map(|i| i.line_total).sum::<Option<f64>>().filter(|_| !e.items.is_empty()).map(|v| (v * 100.0).round() / 100.0);
        let mut adjustment = subtotal.map(|st| ((total - st) * 100.0).round() / 100.0).filter(|a| a.abs() >= 0.5);
        // A discount the owner gave on a bill without line prices still shows as "Discount".
        if let (None, Some(d)) = (adjustment, req.context.discount.filter(|d| *d >= 0.5)) {
            subtotal = Some(((total + d) * 100.0).round() / 100.0);
            adjustment = Some(-d);
        }
        Ok(Bill {
            subtotal,
            adjustment,
            bill_no: self.repos.bills.next_number().await?,
            entry_id: e.id.clone(),
            status,
            customer_id: e.customer_id.clone(),
            customer_name,
            customer_phone: customer.and_then(|c| c.phone),
            items: e.items.clone(),
            total,
            previous_balance,
            total_owed,
            created_at: e.created_at.clone(),
            cancelled_by: None,
            deliveries: vec![],
        })
    }

    /// A correction never deletes: it adds a reversal row and marks the original.
    async fn plan_reversal(&self, now: String, target: Option<&str>) -> AppResult<Plan> {
        let orig = match target {
            Some(id) => self.repos.entries.by_id(id).await?,
            None => self.repos.entries.latest_active().await?,
        };
        let Some(orig) = orig.filter(Entry::is_active) else {
            return Err(AppError::bad_request(
                "nothing_to_reverse",
                "No entry to reverse",
                Some(Spoken::new("Hatane ke liye koi entry nahi mili.", "हटाने के लिए कोई एंट्री नहीं मिली।").en("No entry found to cancel.")),
            ));
        };
        let mut rev = Entry::blank(entry_id(&now), now);
        rev.kind = EntryType::Reversal;
        rev.payment_method = orig.payment_method;
        rev.amount = orig.amount;
        rev.credit_status = orig.credit_status;
        rev.customer_id = orig.customer_id.clone();
        rev.reverses = Some(orig.id.clone());
        rev.items = orig.items.clone();
        rev.source = Source::OwnerEntered;
        rev.note = Some(format!("reversal of {} ({:?})", orig.id, orig.kind));

        let mut ops = vec![self.repos.entries.put_op(&rev)?, self.repos.entries.mark_reversed_op(&orig.id, &rev.id)?];
        let lines: Vec<StockLine> = orig.items.iter().map(StockLine::from).collect();
        match orig.kind {
            EntryType::Sale => ops.extend(self.stock.plan_adjust(&lines, 1.0, false).await?),
            EntryType::Restock => ops.extend(self.stock.plan_adjust(&lines, -1.0, false).await?),
            _ => {}
        }
        if let Some(no) = &orig.bill_no {
            ops.push(self.repos.bills.cancel_op(no, &rev.id)?);
        }
        // A tagged UPI payment goes back to the inbox so it can be tagged again.
        if let Some(txn) = orig.idempotency_key.as_deref().and_then(|k| k.strip_prefix("upi:")) {
            ops.push(self.repos.payments.untag_op(txn)?);
        }
        let (what, what_hi) = match orig.amount {
            Some(a) => (rupees(a), rupees_hi(a)),
            None => (orig.id.clone(), String::new()),
        };
        Ok(Plan {
            ops,
            entry_id: Some(rev.id),
            bill_no: None,
            message: Spoken::new(format!("Pichli entry ({what}) radd kar di. Asli entry record mein rahegi."), format!("पिछली एंट्री {what_hi} रद्द कर दी।"))
                .en(format!("Last entry ({what}) cancelled. The original stays in the record.")),
            balance_of: None,
        })
    }

    async fn execute(&self, plan: Plan, key: &str) -> AppResult<CommitResult> {
        // The guard is op #0, so a failure at index 0 means "already saved".
        let mut ops = vec![self.repos.entries.idempotency_op(key, plan.entry_id.as_deref().unwrap_or("none"))?];
        ops.extend(plan.ops);
        match self.repos.commit(ops).await {
            Ok(()) => {}
            Err(TxError::ConditionFailed(failed)) if failed.contains(&0) => {
                let existing = self.repos.entries.entry_id_for_key(key).await?;
                return Ok(CommitResult { status: CommitStatus::Duplicate, entry_id: existing, bill_no: None, message: duplicate(), alerts: vec![] });
            }
            Err(TxError::ConditionFailed(_)) => {
                return Err(AppError::conflict(
                    "write_conflict",
                    "Data changed while saving",
                    Some(Spoken::new("Kuch badal gaya. Dobara koshish kijiye.", "कुछ बदल गया। दोबारा कोशिश कीजिए।").en("Something changed. Please try again.")),
                ));
            }
            Err(TxError::Other(e)) => return Err(AppError::Internal(e)),
        }
        let message = match plan.balance_of {
            Some((cid, name, name_hi)) => {
                let bal = self.udhaar.balance(&cid).await?;
                Spoken::new(format!("Likh liya. {name} ka ab {} baaki hai.", rupees(bal)), format!("लिख लिया। {name_hi} का अब {} बाकी है।", rupees_hi(bal)))
                    .en(format!("Saved. {name} now owes {}.", rupees(bal)))
            }
            None => plan.message,
        };
        Ok(CommitResult { status: CommitStatus::Saved, entry_id: plan.entry_id, bill_no: plan.bill_no, message, alerts: vec![] })
    }
}
