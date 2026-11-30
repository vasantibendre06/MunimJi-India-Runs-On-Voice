//! Shared state for every request: config, DynamoDB client, the NLP parser, sign-in.
//! Shop data is NOT here: each request gets its own shop scope from the login token (see `shop.rs`).
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use aws_sdk_dynamodb::Client;

use crate::config::Config;
use crate::domain::Session;
use crate::nlp::pipeline::Parser;
use crate::services::auth::AuthService;

#[derive(Clone)]
pub struct AppState(pub Arc<Inner>);

pub struct Inner {
    pub config: Config,
    pub db: Client,
    pub parser: Parser,
    pub xlit: crate::clients::xlit::XlitClient,
    pub auth: AuthService,
    /// token → session (filled on first use; removed on sign-out).
    pub sessions: RwLock<HashMap<String, Session>>,
    /// shop id → shop name (for bills and messages; refreshed when the profile is saved).
    pub shop_names: RwLock<HashMap<String, String>>,
}

impl std::ops::Deref for AppState {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}
