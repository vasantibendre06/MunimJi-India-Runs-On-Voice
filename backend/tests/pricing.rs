//! Units & prices end to end: packet items sold loose, liquids said in kilos, line prices.
//! Needs DynamoDB Local on :8000 and the model in MODEL_DIR.
mod common;

use std::sync::Arc;

use munimji::config::Config;
use munimji::domain::Unit;
use munimji::http::routes::entries::to_commit_request;
use munimji::nlp::followup::apply_followup;
use munimji::nlp::intent::IntentModel;
use munimji::nlp::pipeline::Parser;
use munimji::nlp::types::ParseContext;
use munimji::utils::time::ist_day;

#[tokio::test]
async fn loose_namak_is_asked_once_priced_by_weight_and_saved_as_loose_rate() {
    let shop = common::setup_shop("pricing_loose").await;
    let parser = Parser::new(Arc::new(IntentModel::load(&Config::from_env().model_dir).expect("model")));
    let (customers, items) = (shop.repos.customers.all().await.unwrap(), shop.repos.stock.all().await.unwrap());
    let ctx = ParseContext { shop_id: "test", today: ist_day(0), customers: &customers, items: &items, pending_payment: None, stt_confidence: None };

    // namak is ₹25 per packet; 40 g has no packet price → asked for the loose price per kilo.
    let d = parser.parse("40 gram namak cash", &ctx).unwrap();
    assert!(d.question.as_ref().unwrap().show.contains("khula"), "{:?}", d.question);
    let d = apply_followup(&d, "20", &ctx);
    assert_eq!(d.parsed.amount, Some(0.8), "40 g × ₹20/kg");

    let res = shop.services.ledger.commit(&to_commit_request(d, common::new_key())).await.unwrap();
    let bill = shop.services.bills.get(res.bill_no.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!(bill.items[0].line_total, Some(0.8));
    let namak = shop.repos.stock.by_item("namak").await.unwrap().unwrap();
    assert_eq!((namak.rate, namak.loose_rate, namak.loose_unit), (Some(25.0), Some(20.0), Some(Unit::Kg)), "packet rate untouched");

    // Next time: no question, loose price remembered.
    let items = shop.repos.stock.all().await.unwrap();
    let ctx = ParseContext { shop_id: "test", today: ist_day(0), customers: &customers, items: &items, pending_payment: None, stt_confidence: None };
    let d = parser.parse("aadha kilo namak aur 1 packet namak cash", &ctx).unwrap();
    assert_eq!(d.parsed.amount, Some(35.0), "0.5 kg × ₹20 + 1 packet × ₹25: {:?}", d.readback);

    // Liquids by weight; line price after a single item.
    assert_eq!(parser.parse("1 kilo tel cash", &ctx).unwrap().parsed.amount, Some(160.0));
    shop.teardown().await;
}

#[tokio::test]
async fn new_item_in_grams_is_priced_per_kilo_and_answers_go_to_the_right_question() {
    let shop = common::setup_shop("pricing_daalchini").await;
    let parser = Parser::new(Arc::new(IntentModel::load(&Config::from_env().model_dir).expect("model")));
    let (customers, items) = (shop.repos.customers.all().await.unwrap(), shop.repos.stock.all().await.unwrap());
    let ctx = ParseContext { shop_id: "test", today: ist_day(0), customers: &customers, items: &items, pending_payment: None, stt_confidence: None };

    // "daalchini" contains "chini" but is not cheeni: no "Ye 'cheeni' tha?", the rate is asked per kilo.
    let d = parser.parse("10 gram daalchini aur 1 kilo cheeni cash", &ctx).unwrap();
    let q = d.question.as_ref().unwrap().show.clone();
    assert!(q.contains("daalchini") && q.contains("per kilo"), "{q}");
    // "800" is the rate (₹/kg), not the bill: 10 g × 800 + 1 kg × 45 = 53.
    let d = apply_followup(&d, "800", &ctx);
    assert_eq!(d.parsed.amount, Some(53.0), "{:?}", d.readback);
    // A spoken rate goes to the asked item, not the last line.
    let d = parser.parse("10 gram daalchini aur 2 packet maggi cash", &ctx).unwrap();
    let d = apply_followup(&d, "800 rupaye kilo", &ctx);
    assert_eq!(d.parsed.amount, Some(36.0), "8 + 2 × 14: {:?}", d.readback);
    shop.teardown().await;
}


#[tokio::test]
async fn discount_is_asked_before_saving_and_printed_on_the_bill() {
    use munimji::nlp::followup::ask_discount;
    let shop = common::setup_shop("pricing_discount").await;
    let parser = Parser::new(Arc::new(IntentModel::load(&Config::from_env().model_dir).expect("model")));
    let (customers, items) = (shop.repos.customers.all().await.unwrap(), shop.repos.stock.all().await.unwrap());
    let ctx = ParseContext { shop_id: "test", today: ist_day(0), customers: &customers, items: &items, pending_payment: None, stt_confidence: None };

    // 2 kg cheeni (₹45) + 1 l tel (₹160) = ₹250; the owner confirms, MunimJi asks about a discount.
    let d = parser.parse("do kilo cheeni aur ek litre tel cash", &ctx).unwrap();
    assert_eq!(d.parsed.amount, Some(250.0));
    let asked = ask_discount(&d, &ctx);
    assert!(asked.question.as_ref().unwrap().show.contains("discount") && asked.discount_asked);
    // "nahi" → nothing changes.
    let none = apply_followup(&asked, "nahi", &ctx);
    assert_eq!((none.discount, none.parsed.amount, none.question.is_none()), (None, Some(250.0), true));
    // "10 percent" → ₹25 off; read-back shows subtotal, discount and total.
    let d = apply_followup(&asked, "10 percent", &ctx);
    assert_eq!((d.discount, d.parsed.amount), (Some(25.0), Some(225.0)));
    let rb = d.readback.clone().unwrap();
    assert!(rb.show.contains("discount Rs 25") && rb.show.contains("total Rs 225"), "{}", rb.show);
    // "20 rupaye" → ₹20 off.
    assert_eq!(apply_followup(&asked, "20 rupaye", &ctx).parsed.amount, Some(230.0));

    let res = shop.services.ledger.commit(&to_commit_request(d, common::new_key())).await.unwrap();
    let bill = shop.services.bills.get(res.bill_no.as_deref().unwrap()).await.unwrap().unwrap();
    assert_eq!((bill.subtotal, bill.adjustment, bill.total), (Some(250.0), Some(-25.0), 225.0));
    assert_eq!(bill.items[0].rate_unit, Some(Unit::Kg));
    let receipt = shop.services.bills.receipt_text(&bill);
    assert!(receipt.contains("Discount") && receipt.contains("45/kg"), "{receipt}");
    shop.teardown().await;
}
