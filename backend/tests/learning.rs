//! Self-learning end to end: the owner corrects a misread sentence once → MunimJi gets it (and
//! similar ones) right from then on, keeps it after a restart, and can forget it again.
//! Needs DynamoDB Local on :8000 and the model in MODEL_DIR.
mod common;

use std::sync::Arc;

use munimji::config::Config;
use munimji::nlp::intent::IntentModel;
use munimji::nlp::pipeline::Parser;
use munimji::nlp::types::{Choice, Draft, ParseContext};
use munimji::utils::time::ist_day;
use munimji::validation::parsed::Intent;

fn has_intent_question(d: &Draft) -> bool {
    d.choices.iter().any(|c| matches!(c, Choice::Intent { .. }))
}

#[tokio::test]
async fn a_correction_is_learned_kept_and_can_be_undone() {
    let shop = common::setup_shop("learning").await;
    let parser = Parser::new(Arc::new(IntentModel::load(&Config::from_env().model_dir).expect("model")));
    let (customers, items) = (shop.repos.customers.all().await.unwrap(), shop.repos.stock.all().await.unwrap());
    let ctx = ParseContext { shop_id: "test", today: ist_day(0), customers: &customers, items: &items, pending_payment: None, stt_confidence: None };

    let said = "aaj transport pe 650 lage";
    let before = parser.parse(said, &ctx).unwrap();
    assert_ne!(before.parsed.intent, Intent::LogExpense, "precondition: the model misreads this today");
    let unrelated_before = parser.parse("do kilo cheeni cash", &ctx).unwrap().parsed.intent;

    // Owner taps "Kharcha" (the app re-parses with the chosen intent and keeps the first guess).
    let mut fixed = parser.parse_as(said, &ctx, Intent::LogExpense).unwrap();
    fixed.first_guess = before.first_guess.clone();
    let told = shop.services.learning.learn_from(&fixed, &parser).await.unwrap();
    assert!(told.is_some(), "the owner is told what was learned");

    // Same sentence, and the same kind of sentence with another amount: right, without asking.
    for text in [said, "aaj transport pe 1200 lage"] {
        let d = parser.parse(text, &ctx).unwrap();
        assert_eq!(d.parsed.intent, Intent::LogExpense, "{text}");
        assert!(!has_intent_question(&d), "{text}: should not ask any more");
    }
    // Nothing else changed.
    assert_eq!(parser.parse("do kilo cheeni cash", &ctx).unwrap().parsed.intent, unrelated_before);

    // Restart: memory is empty again (simulated: ONNX allows one model per process), then the
    // lesson is reloaded from DynamoDB.
    let summary = shop.services.learning.summary(&parser).await.unwrap();
    assert_eq!((summary.lessons, summary.first_try_rate), (1, Some(0.0)));
    let id = summary.recent[0].id.clone();
    parser.forget("test", &id);
    assert_eq!(parser.parse(said, &ctx).unwrap().parsed.intent, before.parsed.intent);
    assert_eq!(shop.services.learning.reload(&parser).await.unwrap(), 1);
    assert_eq!(parser.parse(said, &ctx).unwrap().parsed.intent, Intent::LogExpense);

    // Undo: forgotten for good.
    assert!(shop.services.learning.forget(&id, &parser).await.unwrap());
    assert_eq!(parser.parse(said, &ctx).unwrap().parsed.intent, before.parsed.intent);
    assert_eq!(shop.services.learning.reload(&parser).await.unwrap(), 0);

    shop.teardown().await;
}
