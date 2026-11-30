//! Lessons (self-learning): PK=SHOP#<shop>, SK=LESSON#<id>
use super::base::{s, RepoCtx};
use crate::db::keys;
use crate::domain::Lesson;

#[derive(Clone)]
pub struct LessonsRepo(pub(super) RepoCtx);

impl LessonsRepo {
    pub async fn put(&self, l: &Lesson) -> anyhow::Result<()> {
        let item = self.0.to_item(keys::sk(keys::LESSON, &l.id), "lesson", None, l)?;
        self.0.db.put_item().table_name(&self.0.table).set_item(Some(item)).send().await?;
        Ok(())
    }

    /// Newest first.
    pub async fn all(&self) -> anyhow::Result<Vec<Lesson>> {
        self.0.query_prefix(keys::LESSON, true).await
    }

    pub async fn by_id(&self, id: &str) -> anyhow::Result<Option<Lesson>> {
        self.0.get(keys::sk(keys::LESSON, id)).await
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        self.0.db.delete_item().table_name(&self.0.table).key("PK", s(self.0.pk())).key("SK", s(keys::sk(keys::LESSON, id))).send().await?;
        Ok(())
    }
}
