//! Sign-in records (users, OTPs, sessions): PK=AUTH, outside every shop's partition.
use aws_sdk_dynamodb::Client;
use serde::de::DeserializeOwned;
use serde::Serialize;

use super::base::{from_item, s};
use crate::db::keys;
use crate::domain::{OtpChallenge, Session, User};

#[derive(Clone)]
pub struct AuthRepo {
    pub(super) db: Client,
    pub(super) table: String,
}

impl AuthRepo {
    pub fn new(db: Client, table: impl Into<String>) -> Self {
        Self { db, table: table.into() }
    }

    async fn put<T: Serialize>(&self, sk: String, entity: &str, value: &T) -> anyhow::Result<()> {
        let mut item: super::Item = serde_dynamo::to_item(value)?;
        item.insert("PK".into(), s(keys::AUTH_PK));
        item.insert("SK".into(), s(sk));
        item.insert("entity".into(), s(entity));
        self.db.put_item().table_name(&self.table).set_item(Some(item)).send().await?;
        Ok(())
    }

    async fn get<T: DeserializeOwned>(&self, sk: String) -> anyhow::Result<Option<T>> {
        let res = self.db.get_item().table_name(&self.table).key("PK", s(keys::AUTH_PK)).key("SK", s(sk)).send().await?;
        res.item.map(from_item).transpose()
    }

    async fn delete(&self, sk: String) -> anyhow::Result<()> {
        self.db.delete_item().table_name(&self.table).key("PK", s(keys::AUTH_PK)).key("SK", s(sk)).send().await?;
        Ok(())
    }

    pub async fn user(&self, phone: &str) -> anyhow::Result<Option<User>> {
        self.get(keys::sk(keys::PHONE, phone)).await
    }
    pub async fn put_user(&self, u: &User) -> anyhow::Result<()> {
        self.put(keys::sk(keys::PHONE, &u.phone), "user", u).await
    }
    /// Every registered shop (startup: reload each shop's learned sentences).
    pub async fn all_users(&self) -> anyhow::Result<Vec<User>> {
        let mut out = Vec::new();
        let mut start = None;
        loop {
            let res = self
                .db
                .query()
                .table_name(&self.table)
                .key_condition_expression("PK = :pk AND begins_with(SK, :p)")
                .expression_attribute_values(":pk", s(keys::AUTH_PK))
                .expression_attribute_values(":p", s(keys::PHONE))
                .set_exclusive_start_key(start.take())
                .send()
                .await?;
            for item in res.items.unwrap_or_default() {
                out.push(from_item(item)?);
            }
            match res.last_evaluated_key {
                Some(k) if !k.is_empty() => start = Some(k),
                _ => return Ok(out),
            }
        }
    }

    pub async fn otp(&self, phone: &str) -> anyhow::Result<Option<OtpChallenge>> {
        self.get(keys::sk(keys::OTP, phone)).await
    }
    pub async fn put_otp(&self, o: &OtpChallenge) -> anyhow::Result<()> {
        self.put(keys::sk(keys::OTP, &o.phone), "otp", o).await
    }
    pub async fn delete_otp(&self, phone: &str) -> anyhow::Result<()> {
        self.delete(keys::sk(keys::OTP, phone)).await
    }

    pub async fn session(&self, token: &str) -> anyhow::Result<Option<Session>> {
        self.get(keys::sk(keys::SESSION, token)).await
    }
    pub async fn put_session(&self, sess: &Session) -> anyhow::Result<()> {
        self.put(keys::sk(keys::SESSION, &sess.token), "session", sess).await
    }
    pub async fn delete_session(&self, token: &str) -> anyhow::Result<()> {
        self.delete(keys::sk(keys::SESSION, token)).await
    }
}
