//! Speech → draft. Read-only: nothing here writes to the database.
//!   POST /api/nlp/parse     { text, sttConfidence?, pendingTxnId? } → { draft, answer? }
//!   POST /api/nlp/followup  { draft, text }                         → { draft }
//!   POST /api/nlp/choice    { draft, choice }                       → { draft }
//!   POST /api/nlp/reply     { text }                                → { reply: yes|no|other }
//!   POST /api/nlp/remove-item { draft, index }                      → { draft } (✕ on a cart line)
use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::domain::PaymentStatus;
use crate::error::AppResult;
use crate::http::shop::Shop;
use crate::http::state::AppState;
use crate::nlp::extract::{classify_reply, Reply};
use crate::nlp::followup::{apply_choice, apply_followup, remove_item};
use crate::nlp::types::{Choice, Draft, ParseContext, PendingPayment};
use crate::services::answers::Answer;
use crate::utils::time::ist_day;
use crate::validation::parsed::Intent;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseBody {
    pub text: String,
    pub stt_confidence: Option<f64>,
    /// The simulated UPI payment being described ("Rs 240 aaye, kis cheez ke liye?").
    pub pending_txn_id: Option<String>,
}

#[derive(Serialize)]
pub struct ParseResponse {
    pub draft: Draft,
    /// For questions ("Is hafte sabse zyada kya bika?"): the answer, computed from data.
    pub answer: Option<Answer>,
}

/// New items said in Hindi script get their proper Roman spelling (IndicXlit). Only when the draft
/// has new names; the read-back/question are refreshed to use them.
async fn spell_new_names(st: &AppState, mut draft: Draft) -> Draft {
    let words = crate::nlp::naming::words_to_romanize(&draft);
    if words.is_empty() {
        return draft;
    }
    let candidates = st.xlit.romanize(&words).await;
    if crate::nlp::naming::apply_spellings(&mut draft, &candidates) {
        crate::nlp::pipeline::finalize(&mut draft, &ist_day(0));
    }
    draft
}

pub async fn parse(State(st): State<AppState>, shop: Shop, Json(body): Json<ParseBody>) -> AppResult<Json<ParseResponse>> {
    let (customers, items) = shop.context().await?;
    let pending_payment = match &body.pending_txn_id {
        Some(id) => shop
            .repos
            .payments
            .by_txn_id(id)
            .await?
            .filter(|p| p.status == PaymentStatus::Pending)
            .map(|p| PendingPayment { txn_id: p.txn_id, amount: p.amount }),
        None => None,
    };
    let ctx = ParseContext { shop_id: &shop.id, today: ist_day(0), customers: &customers, items: &items, pending_payment, stt_confidence: body.stt_confidence };
    let draft = st.parser.parse(&body.text, &ctx)?;
    let answer = if draft.parsed.intent == Intent::Query { Some(shop.services.answers.answer(&draft.parsed).await?) } else { None };
    let draft = spell_new_names(&st, draft).await;
    Ok(Json(ParseResponse { draft, answer }))
}

#[derive(Deserialize)]
pub struct FollowupBody {
    pub draft: Draft,
    pub text: String,
}

#[derive(Serialize)]
pub struct DraftResponse {
    pub draft: Draft,
}

pub async fn followup(State(st): State<AppState>, shop: Shop, Json(body): Json<FollowupBody>) -> AppResult<Json<DraftResponse>> {
    let (customers, items) = shop.context().await?;
    let ctx = ParseContext { shop_id: &shop.id, today: ist_day(0), customers: &customers, items: &items, pending_payment: body.draft.pending_payment.clone(), stt_confidence: None };
    Ok(Json(DraftResponse { draft: spell_new_names(&st, apply_followup(&body.draft, &body.text, &ctx)).await }))
}

#[derive(Deserialize)]
pub struct ChoiceBody {
    pub draft: Draft,
    pub choice: Choice,
}

pub async fn choice(State(st): State<AppState>, shop: Shop, Json(body): Json<ChoiceBody>) -> AppResult<Json<DraftResponse>> {
    let (customers, items) = shop.context().await?;
    let ctx = ParseContext { shop_id: &shop.id, today: ist_day(0), customers: &customers, items: &items, pending_payment: body.draft.pending_payment.clone(), stt_confidence: None };
    if let Choice::Intent { intent, .. } = &body.choice {
        let mut draft = st.parser.parse_as(&body.draft.transcript, &ctx, *intent)?;
        draft.first_guess = body.draft.first_guess.clone().or(draft.first_guess);
        return Ok(Json(DraftResponse { draft: spell_new_names(&st, draft).await }));
    }
    Ok(Json(DraftResponse { draft: spell_new_names(&st, apply_choice(&body.draft, &body.choice, &ctx)).await }))
}

#[derive(Deserialize)]
pub struct ReplyBody {
    pub text: String,
}

#[derive(Serialize)]
pub struct ReplyResponse {
    pub reply: Reply,
}

pub async fn reply(Json(body): Json<ReplyBody>) -> Json<ReplyResponse> {
    Json(ReplyResponse { reply: classify_reply(&body.text) })
}

#[derive(Deserialize)]
pub struct RemoveBody {
    pub draft: Draft,
    pub index: usize,
}

#[derive(Deserialize)]
pub struct SetRateBody {
    pub draft: Draft,
    pub index: usize,
    pub rate: f64,
}

/// POST /api/nlp/set-rate — the owner typed a line's price on the confirm card.
pub async fn set_rate(shop: Shop, Json(body): Json<SetRateBody>) -> AppResult<Json<DraftResponse>> {
    let (customers, items) = shop.context().await?;
    let ctx = ParseContext { shop_id: &shop.id, today: ist_day(0), customers: &customers, items: &items, pending_payment: body.draft.pending_payment.clone(), stt_confidence: None };
    Ok(Json(DraftResponse { draft: crate::nlp::followup::set_line_rate(&body.draft, body.index, body.rate, &ctx) }))
}

#[derive(Deserialize)]
pub struct DraftBody {
    pub draft: Draft,
}

/// POST /api/nlp/discount-question — after "haan" on a sale, before saving: "Koi discount diya?".
pub async fn discount_question(shop: Shop, Json(body): Json<DraftBody>) -> AppResult<Json<DraftResponse>> {
    let (customers, items) = shop.context().await?;
    let ctx = ParseContext { shop_id: &shop.id, today: ist_day(0), customers: &customers, items: &items, pending_payment: body.draft.pending_payment.clone(), stt_confidence: None };
    Ok(Json(DraftResponse { draft: crate::nlp::followup::ask_discount(&body.draft, &ctx) }))
}

pub async fn remove(shop: Shop, Json(body): Json<RemoveBody>) -> AppResult<Json<DraftResponse>> {
    let (customers, items) = shop.context().await?;
    let ctx = ParseContext { shop_id: &shop.id, today: ist_day(0), customers: &customers, items: &items, pending_payment: body.draft.pending_payment.clone(), stt_confidence: None };
    Ok(Json(DraftResponse { draft: remove_item(&body.draft, body.index, &ctx) }))
}
