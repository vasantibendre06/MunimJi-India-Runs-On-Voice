//! Integration tests for the services layer (DynamoDB Local on :8000).
//! Covers spec §9 acceptance rules that don't need the NLP layer.
mod common;

use common::{parsed, request, setup_shop};
use munimji::domain::{EntryType, PaymentMethod, PaymentStatus, Source, Unit};
use munimji::services::calc;
use munimji::services::ledger::CommitStatus;
use munimji::services::payments::SimulateInput;
use munimji::utils::time::Period;
use munimji::validation::parsed::{CustomerRef, Intent, ParsedItem, QueryMetric, QuerySpec, ReminderSpec};

fn item(name: &str, q: Option<f64>, u: Option<Unit>) -> ParsedItem {
    ParsedItem { name: name.into(), quantity: q, unit: u, rate: None, rate_unit: None, loose: false }
}
fn customer(id: Option<&str>, name: &str) -> Option<CustomerRef> {
    Some(CustomerRef { id: id.map(Into::into), name_spoken: Some(name.into()) })
}

#[tokio::test]
async fn upi_sale_tags_payment_and_reduces_stock() {
    let shop = setup_shop("upi_sale").await;
    let s = &shop.services;
    let pay = s.payments.simulate(SimulateInput { amount: Some(240.0), ..Default::default() }).await.unwrap();
    let before = shop.repos.stock.by_item("basmati chawal").await.unwrap().unwrap().quantity;

    let mut req = request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Upi);
        p.amount = Some(240.0);
        p.source = Source::UpiVerified;
        p.items = vec![item("basmati chawal", Some(2.0), Some(Unit::Kg)), item("tel", None, None)];
        p.customer = customer(Some("c_sharma"), "Sharma ji");
    }));
    req.context.pending_txn_id = Some(pay.payment.txn_id.clone());
    let res = s.ledger.commit(&req).await.unwrap();

    assert_eq!(res.status, CommitStatus::Saved);
    let e = shop.repos.entries.by_id(res.entry_id.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!(e.amount, Some(240.0));
    assert_eq!(e.source, Source::UpiVerified);
    assert_eq!(shop.repos.payments.by_txn_id(&pay.payment.txn_id).await.unwrap().unwrap().status, PaymentStatus::Tagged);
    assert_eq!(shop.repos.stock.by_item("basmati chawal").await.unwrap().unwrap().quantity, before - 2.0);
    shop.teardown().await;
}

#[tokio::test]
async fn duplicate_payment_notification_is_ignored() {
    let shop = setup_shop("dup_payment").await;
    let s = &shop.services;
    let a = s.payments.simulate(SimulateInput { amount: Some(99.0), txn_id: Some("UPI-DUP-1".into()), ..Default::default() }).await.unwrap();
    let b = s.payments.simulate(SimulateInput { amount: Some(99.0), txn_id: Some("UPI-DUP-1".into()), ..Default::default() }).await.unwrap();
    assert!(!a.duplicate);
    assert!(b.duplicate);
    assert_eq!(s.payments.pending().await.unwrap().iter().filter(|p| p.txn_id == "UPI-DUP-1").count(), 1);
    shop.teardown().await;
}

#[tokio::test]
async fn same_commit_twice_adds_nothing() {
    let shop = setup_shop("dup_commit").await;
    let s = &shop.services;
    let before = calc::sales_summary(&s.reports.entries_in(Period::Today).await.unwrap()).total;
    let req = request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Cash);
        p.amount = Some(200.0);
        p.items = vec![item("cheeni", None, None)];
    }));
    let a = s.ledger.commit(&req).await.unwrap();
    let b = s.ledger.commit(&req).await.unwrap();
    assert_eq!(a.status, CommitStatus::Saved);
    assert_eq!(b.status, CommitStatus::Duplicate);
    assert_eq!(a.entry_id, b.entry_id);
    let after = calc::sales_summary(&s.reports.entries_in(Period::Today).await.unwrap()).total;
    assert_eq!(after, before + 200.0);
    shop.teardown().await;
}

#[tokio::test]
async fn cash_sale_without_amount_is_rejected() {
    let shop = setup_shop("no_amount").await;
    let req = request(parsed(Intent::LogSale, |p| p.payment_method = Some(PaymentMethod::Cash)));
    let err = shop.services.ledger.commit(&req).await.unwrap_err();
    assert!(err.to_string().contains("needs amount"), "{err}");
    shop.teardown().await;
}

#[tokio::test]
async fn udhaar_credit_and_settlement() {
    let shop = setup_shop("udhaar").await;
    let s = &shop.services;
    let start = s.udhaar.balance("c_verma").await.unwrap();
    s.ledger
        .commit(&request(parsed(Intent::LogUdhaar, |p| {
            p.amount = Some(350.0);
            p.customer = customer(Some("c_verma"), "Verma ji");
        })))
        .await
        .unwrap();
    assert_eq!(s.udhaar.balance("c_verma").await.unwrap(), start + 350.0);
    let res = s
        .ledger
        .commit(&request(parsed(Intent::SettleUdhaar, |p| {
            p.amount = Some(300.0);
            p.payment_method = Some(PaymentMethod::Cash);
            p.customer = customer(Some("c_verma"), "Verma ji");
        })))
        .await
        .unwrap();
    assert_eq!(s.udhaar.balance("c_verma").await.unwrap(), start + 50.0);
    assert!(res.message.show.contains("baaki hai"), "{}", res.message.show);
    shop.teardown().await;
}

#[tokio::test]
async fn first_udhaar_creates_customer() {
    let shop = setup_shop("new_customer").await;
    let s = &shop.services;
    let mut req = request(parsed(Intent::LogUdhaar, |p| {
        p.amount = Some(120.0);
        p.customer = customer(None, "Mishra ji");
    }));
    req.context.customer_name_hi = Some("मिश्रा जी".into());
    s.ledger.commit(&req).await.unwrap();
    let c = shop.repos.customers.by_name("Mishra ji").await.unwrap().expect("customer created");
    assert_eq!(c.name_hi.as_deref(), Some("मिश्रा जी"));
    assert_eq!(s.udhaar.balance(&c.id).await.unwrap(), 120.0);
    shop.teardown().await;
}

#[tokio::test]
async fn reversal_keeps_original_and_restores_stock() {
    let shop = setup_shop("reversal").await;
    let s = &shop.services;
    let before = shop.repos.stock.by_item("daal").await.unwrap().unwrap().quantity;
    let sale = s
        .ledger
        .commit(&request(parsed(Intent::LogSale, |p| {
            p.payment_method = Some(PaymentMethod::Cash);
            p.amount = Some(120.0);
            p.items = vec![item("daal", Some(1.0), Some(Unit::Kg))];
        })))
        .await
        .unwrap();
    assert_eq!(shop.repos.stock.by_item("daal").await.unwrap().unwrap().quantity, before - 1.0);

    let rev = s.ledger.commit(&request(parsed(Intent::CorrectLast, |_| {}))).await.unwrap();
    let original = shop.repos.entries.by_id(sale.entry_id.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!(original.reversed_by, rev.entry_id, "original kept and marked reversed");
    assert_eq!(shop.repos.entries.by_id(rev.entry_id.as_deref().unwrap()).await.unwrap().unwrap().kind, EntryType::Reversal);
    assert_eq!(shop.repos.stock.by_item("daal").await.unwrap().unwrap().quantity, before);
    shop.teardown().await;
}

#[tokio::test]
async fn restock_adds_stock_and_expense() {
    let shop = setup_shop("restock").await;
    let s = &shop.services;
    let before = shop.repos.stock.by_item("basmati chawal").await.unwrap().unwrap().quantity;
    let exp_before = calc::expenses(&s.reports.entries_in(Period::Today).await.unwrap());
    s.ledger
        .commit(&request(parsed(Intent::LogRestock, |p| {
            p.amount = Some(2000.0);
            p.items = vec![item("basmati chawal", Some(50.0), Some(Unit::Kg))];
        })))
        .await
        .unwrap();
    assert_eq!(shop.repos.stock.by_item("basmati chawal").await.unwrap().unwrap().quantity, before + 50.0);
    assert_eq!(calc::expenses(&s.reports.entries_in(Period::Today).await.unwrap()), exp_before + 2000.0);
    shop.teardown().await;
}

#[tokio::test]
async fn only_watched_items_warn() {
    let shop = setup_shop("stock_watch").await;
    let s = &shop.services;
    assert!(s.stock.alerts().await.unwrap().is_empty());
    s.ledger
        .commit(&request(parsed(Intent::SetReminder, |p| {
            p.reminder = Some(ReminderSpec { remind_on: None, stock_below: None, item: Some("tel".into()), customer_id: None });
        })))
        .await
        .unwrap();
    let alerts = s.stock.alerts().await.unwrap();
    assert_eq!(alerts.len(), 1);
    assert!(alerts[0].show.starts_with("tel ") && alerts[0].show.contains("khatam"), "{}", alerts[0].show);
    shop.teardown().await;
}

#[tokio::test]
async fn due_reminder_drafts_hindi_and_mock_sends() {
    let shop = setup_shop("reminder").await;
    let s = &shop.services;
    s.ledger
        .commit(&request(parsed(Intent::SetReminder, |p| {
            p.amount = Some(500.0);
            p.customer = customer(Some("c_sharma"), "Sharma ji");
            p.reminder = Some(ReminderSpec { remind_on: Some("2000-01-01".into()), stock_below: None, item: None, customer_id: Some("c_sharma".into()) });
        })))
        .await
        .unwrap();
    let due = s.reminders.due().await.unwrap();
    assert_eq!(due.len(), 1);
    assert!(due[0].prompt.as_ref().unwrap().show.contains("Sharma ji ka Rs 500 aaj yaad dilana tha"));
    assert!(due[0].draft.as_ref().unwrap().hi.contains("शर्मा जी"));
    let sent = s.reminders.send(&due[0].reminder.id).await.unwrap().unwrap();
    assert_eq!(sent.delivery.status, "sent (mock)");
    assert!(s.reminders.due().await.unwrap().is_empty());
    shop.teardown().await;
}

#[tokio::test]
async fn dashboard_totals_equal_ledger_sum() {
    let shop = setup_shop("dashboard").await;
    let s = &shop.services;
    for period in [Period::Today, Period::Week, Period::Month] {
        let dash = s.reports.dashboard(period).await.unwrap();
        let ledger = s.reports.ledger(period).await.unwrap();
        let ledger_sales: f64 = ledger
            .rows
            .iter()
            .filter(|r| r.entry.kind == EntryType::Sale && r.entry.reversed_by.is_none())
            .filter_map(|r| r.entry.amount)
            .sum();
        assert_eq!(dash.sales.total, (ledger_sales * 100.0).round() / 100.0, "{period:?}");
        assert_eq!(dash.sales.total, dash.sales.upi + dash.sales.cash + dash.sales.udhaar, "{period:?} split");
    }
    shop.teardown().await;
}

#[tokio::test]
async fn answers_top_items_from_data() {
    let shop = setup_shop("answers").await;
    let mut p = parsed(Intent::Query, |_| {});
    p.query = Some(QuerySpec { metric: QueryMetric::TopItems, period: Period::Week });
    let ans = shop.services.answers.answer(&p).await.unwrap();
    assert!(ans.spoken.show.starts_with("Is hafte sabse zyada "), "{}", ans.spoken.show);
    shop.teardown().await;
}

// ---------------------------------------------------------------- bills

use munimji::domain::{BillStatus, DeliveryChannel};

#[tokio::test]
async fn every_sale_gets_a_numbered_bill() {
    let shop = setup_shop("bill_paid").await;
    let s = &shop.services;
    let a = s.ledger.commit(&request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Upi);
        p.amount = Some(240.0);
        p.items = vec![item("basmati chawal", Some(2.0), Some(Unit::Kg)), item("tel", None, None)];
        p.customer = customer(Some("c_sharma"), "Sharma ji");
    }))).await.unwrap();
    let b = s.ledger.commit(&request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Cash);
        p.amount = Some(45.0);
        p.items = vec![item("cheeni", Some(1.0), Some(Unit::Kg))];
    }))).await.unwrap();
    let (na, nb) = (a.bill_no.clone().unwrap(), b.bill_no.clone().unwrap());
    assert_eq!((na.as_str(), nb.as_str()), ("MJ-000001", "MJ-000002"));
    let bill = s.bills.get(&na).await.unwrap().unwrap();
    assert_eq!(bill.status, BillStatus::PaidUpi);
    assert_eq!(bill.customer_name.as_deref(), Some("Sharma ji"));
    let text = s.bills.receipt_text(&bill);
    assert!(text.contains("2 kg basmati chawal") && text.contains("Rs 240") && text.contains("PAID - UPI"), "{text}");
    let entry = shop.repos.entries.by_id(a.entry_id.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!(entry.bill_no.as_deref(), Some("MJ-000001"));
    shop.teardown().await;
}

#[tokio::test]
async fn udhaar_bill_shows_previous_and_total_owed() {
    let shop = setup_shop("bill_udhaar").await;
    let s = &shop.services;
    let before = s.udhaar.balance("c_sharma").await.unwrap(); // seeded: 500
    let res = s.ledger.commit(&request(parsed(Intent::LogUdhaar, |p| {
        p.amount = Some(350.0);
        p.customer = customer(Some("c_sharma"), "Sharma ji");
    }))).await.unwrap();
    let bill = s.bills.get(res.bill_no.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!(bill.status, BillStatus::Udhaar);
    assert_eq!(bill.previous_balance, Some(before));
    assert_eq!(bill.total_owed, Some(before + 350.0));
    let text = s.bills.receipt_text(&bill);
    assert!(text.contains("NOT PAID") && text.contains("KUL BAAKI"), "{text}");
    shop.teardown().await;
}

#[tokio::test]
async fn reversal_cancels_bill_and_delivery_is_logged() {
    let shop = setup_shop("bill_cancel").await;
    let s = &shop.services;
    let sale = s.ledger.commit(&request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Cash);
        p.amount = Some(120.0);
        p.items = vec![item("daal", Some(1.0), Some(Unit::Kg))];
    }))).await.unwrap();
    let no = sale.bill_no.unwrap();
    let bill = s.bills.get(&no).await.unwrap().unwrap();
    let sent = s.bills.deliver(&bill, DeliveryChannel::Sms, Some("+91 90000 00000".into())).await.unwrap();
    assert_eq!(sent.delivery.status, "sent (mock)");
    assert!(sent.message.unwrap().contains("PAID (Cash)"));

    s.ledger.commit(&request(parsed(Intent::CorrectLast, |_| {}))).await.unwrap();
    let bill = s.bills.get(&no).await.unwrap().unwrap();
    assert_eq!(bill.status, BillStatus::Cancelled);
    assert!(bill.cancelled_by.is_some());
    assert_eq!(bill.deliveries.len(), 1);
    shop.teardown().await;
}

// ---------------------------------------------------------------- rates

#[tokio::test]
async fn sale_lines_carry_rates_and_bill_shows_discount() {
    let shop = setup_shop("rates_bill").await;
    let s = &shop.services;
    // 2 kg basmati @ 100 = 200, owner chose to bill 190.
    let res = s.ledger.commit(&request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Cash);
        p.amount = Some(190.0);
        p.items = vec![item("basmati chawal", Some(2.0), Some(Unit::Kg))];
    }))).await.unwrap();
    let bill = s.bills.get(res.bill_no.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!(bill.items[0].rate, Some(100.0));
    assert_eq!(bill.items[0].line_total, Some(200.0));
    assert_eq!(bill.subtotal, Some(200.0));
    assert_eq!(bill.adjustment, Some(-10.0));
    let text = s.bills.receipt_text(&bill);
    assert!(text.contains("@ Rs 100") && text.contains("Chhoot"), "{text}");
    shop.teardown().await;
}

#[tokio::test]
async fn rate_told_during_sale_is_saved_with_history() {
    let shop = setup_shop("rates_new").await;
    let s = &shop.services;
    let mut req = request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Cash);
        p.amount = Some(220.0);
        p.items = vec![item("basmati chawal", Some(2.0), Some(Unit::Kg))];
    }));
    req.context.new_rates.insert("basmati chawal".into(), 110.0);
    s.ledger.commit(&req).await.unwrap();
    let stock = shop.repos.stock.by_item("basmati chawal").await.unwrap().unwrap();
    assert_eq!(stock.rate, Some(110.0));
    assert_eq!(stock.rate_on.as_deref(), Some(munimji::utils::time::ist_day(0).as_str()));
    let hist = s.rates.history(Some("basmati chawal")).await.unwrap();
    assert_eq!(hist.len(), 1);
    assert_eq!((hist[0].previous, hist[0].rate), (Some(100.0), 110.0));
    shop.teardown().await;
}

#[tokio::test]
async fn spoken_rate_update_and_daily_card() {
    let shop = setup_shop("rates_set").await;
    let s = &shop.services;
    assert!(s.rates.card().await.unwrap().needs_check, "seeded rates are from yesterday");
    let mut p = parsed(Intent::SetRate, |_| {});
    p.items = vec![ParsedItem { name: "tukda chawal".into(), quantity: None, unit: None, rate: Some(55.0), rate_unit: None, loose: false }];
    let res = s.ledger.commit(&request(p)).await.unwrap();
    assert!(res.message.show.contains("Rate likh liya"), "{}", res.message.show);
    assert_eq!(shop.repos.stock.by_item("tukda chawal").await.unwrap().unwrap().rate, Some(55.0));
    s.rates.confirm_all().await.unwrap();
    assert!(!s.rates.card().await.unwrap().needs_check);
    shop.teardown().await;
}

#[tokio::test]
async fn new_rice_type_is_created_with_its_rate() {
    let shop = setup_shop("rates_new_type").await;
    let s = &shop.services;
    let mut req = request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Cash);
        p.amount = Some(160.0);
        p.items = vec![item("shahnai chawal", Some(2.0), Some(Unit::Kg))];
    }));
    req.context.new_types.insert("shahnai chawal".into(), "chawal".into());
    req.context.new_rates.insert("shahnai chawal".into(), 80.0);
    let res = s.ledger.commit(&req).await.unwrap();
    let it = shop.repos.stock.by_item("shahnai chawal").await.unwrap().expect("new type created");
    assert_eq!((it.family.as_deref(), it.variant.as_deref(), it.rate), (Some("chawal"), Some("Shahnai"), Some(80.0)));
    let bill = s.bills.get(res.bill_no.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!(bill.items[0].line_total, Some(160.0));
    shop.teardown().await;
}

#[tokio::test]
async fn new_item_sold_with_a_price_joins_the_catalogue_with_that_rate() {
    let shop = setup_shop("rates_new_item").await;
    let s = &shop.services;
    // "2 kilo pyaaz 40 rupaye kilo" — pyaaz was never in the shop's list.
    let mut req = request(parsed(Intent::LogSale, |p| {
        p.payment_method = Some(PaymentMethod::Cash);
        p.amount = Some(80.0);
        p.items = vec![item("pyaaz", Some(2.0), Some(Unit::Kg))];
    }));
    req.context.new_rates.insert("pyaaz".into(), 40.0);
    let res = s.ledger.commit(&req).await.unwrap();
    let bill = s.bills.get(res.bill_no.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!((bill.items[0].rate, bill.items[0].line_total), (Some(40.0), Some(80.0)));
    let stock = shop.repos.stock.by_item("pyaaz").await.unwrap().expect("pyaaz added to the catalogue");
    assert_eq!((stock.rate, stock.unit), (Some(40.0), Unit::Kg));
    assert_eq!(s.rates.history(Some("pyaaz")).await.unwrap().len(), 1);
    shop.teardown().await;
}

#[tokio::test]
async fn stock_screen_edit_renames_converts_units_and_merges() {
    use munimji::services::catalogue::ItemEdit;
    let shop = setup_shop("catalogue_edit").await;
    let s = &shop.services;
    // A badly named test item, priced per gram by mistake.
    let mut bad = munimji::domain::StockItem::new("cola namak", Unit::G);
    bad.quantity = 500.0;
    bad.rate = Some(62.0);
    shop.repos.commit(vec![shop.repos.stock.put_op(&bad).unwrap()]).await.unwrap();

    // Rename + per kilo: stock converts (500 g → 0.5 kg), old name kept as an alias.
    let e = ItemEdit { name: Some("Kala Namak".into()), name_hi: Some("काला नमक".into()), unit: Some(Unit::Kg), rate: Some(80.0), ..Default::default() };
    let it = s.catalogue.edit("cola namak", &e).await.unwrap();
    assert_eq!((it.item.as_str(), it.unit, it.quantity, it.rate), ("kala namak", Unit::Kg, 0.5, Some(80.0)));
    assert!(it.aliases.contains(&"cola namak".to_string()));
    assert!(shop.repos.stock.by_item("cola namak").await.unwrap().is_none());

    // Renaming onto an existing item merges them.
    let dup = munimji::domain::StockItem::new("dazen aam", Unit::Pcs);
    shop.repos.commit(vec![shop.repos.stock.put_op(&dup).unwrap()]).await.unwrap();
    let before = shop.repos.stock.by_item("anda").await.unwrap().unwrap().quantity;
    let merged = s.catalogue.edit("dazen aam", &ItemEdit { name: Some("anda".into()), ..Default::default() }).await.unwrap();
    assert_eq!(merged.item, "anda");
    assert_eq!(merged.quantity, before);
    assert!(merged.aliases.contains(&"dazen aam".to_string()));
    shop.teardown().await;
}
