use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::Database;
use crate::core::error::CoreResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentProject {
    pub id: String,
    pub name: String,
    pub package_name: Option<String>,
    pub project_dir: String,
    pub opened_at: i64,
    pub available: bool,
}

impl Database {
    pub fn recent_upsert(&self, project: &RecentProject) -> CoreResult<()> {
        self.lock().execute(
            "INSERT INTO recent_projects (id, name, package_name, project_dir, opened_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, package_name = excluded.package_name,
                project_dir = excluded.project_dir, opened_at = excluded.opened_at",
            params![
                project.id,
                project.name,
                project.package_name,
                project.project_dir,
                project.opened_at
            ],
        )?;
        Ok(())
    }

    pub fn recent_list(&self, limit: usize) -> CoreResult<Vec<RecentProject>> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT id, name, package_name, project_dir, opened_at FROM recent_projects
             ORDER BY opened_at DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            Ok(RecentProject {
                id: row.get(0)?,
                name: row.get(1)?,
                package_name: row.get(2)?,
                project_dir: row.get(3)?,
                opened_at: row.get(4)?,
                available: false,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn recent_remove(&self, id: &str) -> CoreResult<bool> {
        Ok(self
            .lock()
            .execute("DELETE FROM recent_projects WHERE id = ?1", [id])?
            > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, opened_at: i64) -> RecentProject {
        RecentProject {
            id: id.into(),
            name: id.into(),
            package_name: None,
            project_dir: format!("/projects/{id}"),
            opened_at,
            available: false,
        }
    }

    #[test]
    fn recent_projects_are_ordered_updated_and_removed() {
        let db = Database::open_in_memory().unwrap();
        db.recent_upsert(&entry("a", 1)).unwrap();
        db.recent_upsert(&entry("b", 2)).unwrap();
        let mut updated = entry("a", 3);
        updated.package_name = Some("com.example".into());
        db.recent_upsert(&updated).unwrap();

        let list = db.recent_list(10).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "a");
        assert_eq!(list[0].package_name.as_deref(), Some("com.example"));
        assert_eq!(db.recent_list(1).unwrap().len(), 1);

        assert!(db.recent_remove("b").unwrap());
        assert!(!db.recent_remove("b").unwrap());
        assert_eq!(db.recent_list(10).unwrap().len(), 1);
    }
}
