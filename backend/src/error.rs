//! Application error: HTTP status + stable code + optional spoken message for the owner.
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

use crate::domain::Spoken;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{message}")]
    BadRequest { code: &'static str, message: String, spoken: Option<Spoken> },
    #[error("{0} not found")]
    NotFound(String),
    /// Not signed in, or the session ended.
    #[error("sign in required")]
    Unauthorized,
    #[error("{message}")]
    Conflict { code: &'static str, message: String, spoken: Option<Spoken> },
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn bad_request(code: &'static str, message: impl Into<String>, spoken: Option<Spoken>) -> Self {
        Self::BadRequest { code, message: message.into(), spoken }
    }
    pub fn conflict(code: &'static str, message: impl Into<String>, spoken: Option<Spoken>) -> Self {
        Self::Conflict { code, message: message.into(), spoken }
    }
    pub fn internal(err: impl Into<anyhow::Error>) -> Self {
        Self::Internal(err.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, spoken) = match &self {
            AppError::BadRequest { code, spoken, .. } => (StatusCode::BAD_REQUEST, *code, spoken.clone()),
            AppError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found", None),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized", Some(Spoken::new("Dobara sign in kijiye.", "दोबारा साइन इन कीजिए।").en("Please sign in again."))),
            AppError::Conflict { code, spoken, .. } => (StatusCode::CONFLICT, *code, spoken.clone()),
            AppError::Internal(err) => {
                tracing::error!(error = ?err, "internal error");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal", None)
            }
        };
        let message = if matches!(self, AppError::Internal(_)) { "Internal error".to_string() } else { self.to_string() };
        let spoken = spoken.unwrap_or_else(|| Spoken::new("Kuch gadbad hui. Dobara koshish kijiye.", "कुछ गड़बड़ हुई। दोबारा कोशिश कीजिए।").en("Something went wrong. Please try again."));
        (status, Json(json!({ "error": { "code": code, "message": message, "spoken": spoken } }))).into_response()
    }
}
