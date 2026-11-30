//! The only write endpoints. Called after the owner says "haan".
//!   POST /api/entries                 { draft, idempotencyKey } → CommitResult (incl. billNo)
//!   POST /api/entries/{id}/reverse    { idempotencyKey }        → CommitResult
//!   GET  /api/closing                                           → "Aaj Rs X UPI aaya. Cash kitna aaya?"
//!   POST /api/closing                 { text }                  → { draft? , message }
use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::domain::{PaymentMethod, Spoken};
use crate::error::{AppError, AppResult};
use crate::http::shop::Shop;
use crate::http::state::AppState;
use crate::nlp::extract::extract;
use crate::nlp::pipeline::finalize;
use crate::nlp::types::{Draft, ParseContext, RawSlots};
use crate::services::answers::Answer;
use crate::services::calc;
use crate::services::ledger::CommitResult;
use crate::utils::format::{rupees, rupees_hi};
use crate::utils::time::{ist_day, Period};
use crate::validation::commit::{CommitContext, CommitRequest};
use crate::validation::parsed::{Intent, ParsedUtterance};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitBody {
    pub draft: Draft,
    pub idempotency_key: String,
}

/// Draft (what the app showed) → CommitRequest (what the ledger needs).
pub fn to_commit_request(d: Draft, key: String) -> CommitRequest {
    let item_names_hi: HashMap<String, String> = d.items.iter().filter_map(|i| i.name_hi.clone().map(|h| (i.name.clone(), h))).collect();
    CommitRequest {
        idempotency_key: key,
        context: CommitContext {
            pending_txn_id: d.pending_payment.as_ref().map(|p| p.txn_id.clone()),
            note: d.note.clone(),
            customer_name_hi: d.customer.as_ref().and_then(|c| c.display_hi.clone()),
            // A loose price ("namak khula ₹20/kg") is saved as the loose rate, never as the packet rate.
            new_rates: d.items.iter().filter(|i| i.rate_is_new && !i.loose).filter_map(|i| i.rate.map(|r| (i.name.clone(), r))).collect(),
            new_loose_rates: d.items.iter().filter(|i| i.rate_is_new && i.loose)
                .filter_map(|i| Some((i.name.clone(), (i.rate?, i.stock_unit.unwrap_or(crate::domain::Unit::Kg))))).collect(),
            new_types: d.items.iter().filter_map(|i| i.new_type_of.clone().map(|f| (i.name.clone(), f))).collect(),
            item_names_hi,
            discount: d.discount,
        },
        parsed: d.parsed,
    }
}

/// The commit result plus what MunimJi learned from the owner's corrections.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResponse {
    #[serde(flatten)]
    pub result: CommitResult,
    pub learned: Option<crate::domain::Spoken>,
}

pub async fn commit(State(st): State<AppState>, shop: Shop, Json(body): Json<CommitBody>) -> AppResult<Json<CommitResponse>> {
    let draft = body.draft.clone();
    let req = to_commit_request(body.draft, body.idempotency_key);
    req.validate().map_err(|e| AppError::bad_request("invalid", e.join("; "), None))?;
    let result = shop.services.ledger.commit(&req).await?;
    // Learning never blocks or fails a sale: errors are logged only. A replayed (idempotent) commit learns nothing new.
    let fresh = !matches!(result.status, crate::services::ledger::CommitStatus::Duplicate);
    let learned = if fresh {
        shop.services.learning.learn_from(&draft, &st.parser).await.unwrap_or_else(|e| {
            tracing::warn!(error = %e, "learning failed");
            None
        })
    } else {
        None
    };
    Ok(Json(CommitResponse { result, learned }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseBody {
    pub idempotency_key: String,
}

pub async fn reverse(shop: Shop, Path(id): Path<String>, Json(body): Json<ReverseBody>) -> AppResult<Json<CommitResult>> {
    Ok(Json(shop.services.ledger.reverse(&id, &body.idempotency_key).await?))
}

pub async fn closing_prompt(shop: Shop) -> AppResult<Json<Answer>> {
    Ok(Json(shop.services.answers.closing_prompt().await?))
}

#[derive(Deserialize)]
pub struct ClosingBody {
    pub text: String,
}

#[derive(Serialize)]
pub struct ClosingResponse {
    /// A cash sale for the cash not yet written down today; confirm it like any entry.
    pub draft: Option<Draft>,
    pub message: Spoken,
}

/// "Cash kitna aaya?" → "3000". Cash already logged today is subtracted, so totals stay right.
pub async fn closing(shop: Shop, Json(body): Json<ClosingBody>) -> AppResult<Json<ClosingResponse>> {
    let (customers, items) = shop.context().await?;
    let today = ist_day(0);
    let ctx = ParseContext { shop_id: &shop.id, today: today.clone(), customers: &customers, items: &items, pending_payment: None, stt_confidence: None };
    let ex = extract(&body.text, &ctx, false);
    let Some(counted) = ex.amount().or_else(|| ex.items.loose_quantities.first().map(|q| q.value)) else {
        return Ok(Json(ClosingResponse { draft: None, message: Spoken::new("Kitne rupaye cash aaya?", "कितने रुपये कैश आया?").en("How much cash came in (₹)?") }));
    };
    let logged = calc::sales_summary(&shop.services.reports.entries_in(Period::Today).await?).cash;
    let missing = counted - logged;
    if missing <= 0.0 {
        return Ok(Json(ClosingResponse {
            draft: None,
            message: Spoken::new(format!("Aaj ka {} cash pehle se likha hai.", rupees(logged)), format!("आज का {} कैश पहले से लिखा है।", rupees_hi(logged)))
                .en(format!("Today's {} cash is already recorded.", rupees(logged))),
        }));
    }
    let mut parsed = ParsedUtterance::empty(Intent::LogSale);
    parsed.payment_method = Some(PaymentMethod::Cash);
    parsed.amount = Some(missing);
    parsed.confidence = 0.95;
    let mut draft = Draft {
        parsed,
        transcript: body.text,
        items: vec![],
        customer: None,
        note: Some("din ka baaki cash (closing)".into()),
        pending_payment: None,
        awaiting: None,
        choices: vec![],
        question: None,
        readback: None,
        prediction: None,
        raw: RawSlots::default(),
        spoken_amount: None,
        rate_total: None,
        amount_chosen: true,
        first_guess: None,
        discount: None,
        discount_asked: false,
        discount_base: None,
    };
    finalize(&mut draft, &today);
    Ok(Json(ClosingResponse {
        draft: Some(draft),
        message: Spoken::new(
            format!("Pehle se {} cash likha tha. Baaki {} cash bikri likhun?", rupees(logged), rupees(missing)),
            format!("पहले से {} कैश लिखा था। बाकी {} कैश बिक्री लिखूँ?", rupees_hi(logged), rupees_hi(missing)),
        )
        .en(format!("{} cash was already recorded. Record the remaining {} as cash sales?", rupees(logged), rupees(missing))),
    }))
}
