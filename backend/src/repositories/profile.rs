//! The shop's profile: PK=SHOP#<shop>, SK=PROFILE
use super::base::RepoCtx;
use crate::db::keys;
use crate::domain::ShopProfile;

#[derive(Clone)]
pub struct ProfileRepo(pub(super) RepoCtx);

impl ProfileRepo {
    pub async fn get(&self) -> anyhow::Result<Option<ShopProfile>> {
        self.0.get(keys::PROFILE.to_string()).await
    }

    pub async fn put(&self, p: &ShopProfile) -> anyhow::Result<()> {
        let item = self.0.to_item(keys::PROFILE.to_string(), "profile", None, p)?;
        self.0.db.put_item().table_name(&self.0.table).set_item(Some(item)).send().await?;
        Ok(())
    }
}
