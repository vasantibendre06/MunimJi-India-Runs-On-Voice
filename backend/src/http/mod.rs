//! HTTP layer: routing only. Handlers parse the request, call one service, return JSON.
pub mod routes;
pub mod shop;
pub mod state;

use axum::routing::{get, post};
use axum::Router;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use state::AppState;

pub fn router(state: AppState) -> Router {
    use routes::*;
    let api = Router::new()
        // sign in (no token needed) / account (token needed)
        .route("/auth/otp", post(auth::request_otp))
        .route("/auth/verify", post(auth::verify))
        .route("/auth/logout", post(auth::logout))
        .route("/me", get(auth::me))
        .route("/profile", axum::routing::put(auth::save_profile))
        // speech → draft (read-only)
        .route("/nlp/parse", post(nlp::parse))
        .route("/nlp/followup", post(nlp::followup))
        .route("/nlp/choice", post(nlp::choice))
        .route("/nlp/reply", post(nlp::reply))
        .route("/nlp/remove-item", post(nlp::remove))
        .route("/nlp/set-rate", post(nlp::set_rate))
        .route("/nlp/discount-question", post(nlp::discount_question))
        // writes (after "haan")
        .route("/entries", post(entries::commit))
        .route("/entries/{id}/reverse", post(entries::reverse))
        .route("/closing", get(entries::closing_prompt).post(entries::closing))
        // screens
        .route("/context", get(views::context))
        .route("/ledger", get(views::ledger))
        .route("/dashboard", get(views::dashboard))
        .route("/udhaar", get(views::udhaar))
        .route("/stock", get(views::stock))
        .route("/stock/alerts", get(views::stock_alerts))
        .route("/stock/{item}/edit", post(views::edit_item))
        // reminders
        .route("/reminders", get(reminders::list))
        .route("/reminders/due", get(reminders::due))
        .route("/reminders/{id}/send", post(reminders::send))
        .route("/reminders/{id}/dismiss", post(reminders::dismiss))
        // simulated UPI
        .route("/payments/simulate", post(payments::simulate))
        .route("/payments/pending", get(payments::pending))
        // rates (daily card, confirm, history)
        .route("/rates", get(rates::card))
        .route("/rates/confirm", post(rates::confirm))
        .route("/rates/save", post(rates::save))
        .route("/rates/history", get(rates::history))
        .route("/learning", get(learning::summary))
        .route("/learning/{id}", axum::routing::delete(learning::forget))
        // bills
        .route("/bills", get(bills::list))
        .route("/bills/{no}", get(bills::get))
        .route("/bills/{no}/receipt", get(bills::receipt))
        .route("/bills/{no}/html", get(bills::html))
        .route("/bills/{no}/deliver", post(bills::deliver))
        // demo
        .route("/admin/reset", post(admin::reset));

    Router::new()
        .route("/health", get(admin::health))
        .nest("/api", api)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
