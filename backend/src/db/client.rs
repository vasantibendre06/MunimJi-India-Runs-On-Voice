//! DynamoDB client. Points at DynamoDB Local unless the endpoint is empty (then real AWS).
use aws_config::{BehaviorVersion, Region};
use aws_sdk_dynamodb::config::Credentials;
use aws_sdk_dynamodb::Client;

use crate::config::DynamoConfig;

pub async fn create_client(cfg: &DynamoConfig) -> Client {
    let mut loader = aws_config::defaults(BehaviorVersion::latest()).region(Region::new(cfg.region.clone()));
    if !cfg.endpoint.is_empty() {
        loader = loader
            .endpoint_url(&cfg.endpoint)
            .credentials_provider(Credentials::new("local", "local", None, None, "dynamodb-local"));
    }
    Client::new(&loader.load().await)
}
