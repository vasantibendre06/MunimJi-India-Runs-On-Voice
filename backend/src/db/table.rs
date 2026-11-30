//! Table definition and create/delete helpers (used by bins and tests).
use std::time::Duration;

use anyhow::Context;
use aws_sdk_dynamodb::types::{
    AttributeDefinition, BillingMode, GlobalSecondaryIndex, KeySchemaElement, KeyType, Projection, ProjectionType,
    ScalarAttributeType, TableStatus,
};
use aws_sdk_dynamodb::Client;

use super::keys::GSI1;

fn attr(name: &str) -> anyhow::Result<AttributeDefinition> {
    Ok(AttributeDefinition::builder().attribute_name(name).attribute_type(ScalarAttributeType::S).build()?)
}

fn key(name: &str, kind: KeyType) -> anyhow::Result<KeySchemaElement> {
    Ok(KeySchemaElement::builder().attribute_name(name).key_type(kind).build()?)
}

pub async fn table_exists(db: &Client, table: &str) -> anyhow::Result<bool> {
    match db.describe_table().table_name(table).send().await {
        Ok(_) => Ok(true),
        Err(err) if err.as_service_error().is_some_and(|e| e.is_resource_not_found_exception()) => Ok(false),
        Err(err) => Err(err).context("describe table"),
    }
}

/// Create the table with GSI1 (on-demand billing). No-op if it exists.
pub async fn create_table(db: &Client, table: &str) -> anyhow::Result<()> {
    if table_exists(db, table).await? {
        return Ok(());
    }
    db.create_table()
        .table_name(table)
        .billing_mode(BillingMode::PayPerRequest)
        .attribute_definitions(attr("PK")?)
        .attribute_definitions(attr("SK")?)
        .attribute_definitions(attr("GSI1PK")?)
        .attribute_definitions(attr("GSI1SK")?)
        .key_schema(key("PK", KeyType::Hash)?)
        .key_schema(key("SK", KeyType::Range)?)
        .global_secondary_indexes(
            GlobalSecondaryIndex::builder()
                .index_name(GSI1)
                .key_schema(key("GSI1PK", KeyType::Hash)?)
                .key_schema(key("GSI1SK", KeyType::Range)?)
                .projection(Projection::builder().projection_type(ProjectionType::All).build())
                .build()?,
        )
        .send()
        .await
        .context("create table")?;

    for _ in 0..60 {
        let desc = db.describe_table().table_name(table).send().await?;
        if desc.table().and_then(|t| t.table_status()) == Some(&TableStatus::Active) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    anyhow::bail!("table {table} did not become active")
}

pub async fn delete_table(db: &Client, table: &str) -> anyhow::Result<()> {
    if table_exists(db, table).await? {
        db.delete_table().table_name(table).send().await.context("delete table")?;
    }
    Ok(())
}
