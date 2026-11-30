mod migrations;
mod recent;
pub mod settings;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::{params, Connection, OptionalExtension};

use crate::core::error::{CoreError, CoreResult, ErrorPayload};
use crate::core::jobs::{JobId, JobSnapshot, JobState};
use crate::core::time::now_millis;

pub use migrations::{Migration, MIGRATIONS};
pub use recent::RecentProject;

#[derive(Clone)]
pub struct Database {
    connection: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> CoreResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| CoreError::io(format!("creating {}", parent.display()), error))?;
        }
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        Self::initialize(connection)
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(connection: Connection) -> CoreResult<Self> {
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        let database = Self {
            connection: Arc::new(Mutex::new(connection)),
        };
        database.migrate()?;
        Ok(database)
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn migrate(&self) -> CoreResult<()> {
        let mut connection = self.lock();
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                applied_at INTEGER NOT NULL
            );",
        )?;
        let current: u32 = connection.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;
        for migration in MIGRATIONS.iter().filter(|m| m.version > current) {
            let transaction = connection.transaction()?;
            transaction
                .execute_batch(migration.sql)
                .map_err(|error| CoreError::Migration {
                    version: migration.version,
                    reason: error.to_string(),
                })?;
            transaction.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                params![migration.version, migration.name, now_millis()],
            )?;
            transaction.commit()?;
            tracing::info!(
                version = migration.version,
                name = migration.name,
                "applied database migration"
            );
        }
        Ok(())
    }

    pub fn schema_version(&self) -> CoreResult<u32> {
        Ok(self.lock().query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?)
    }

    pub fn settings_all(&self) -> CoreResult<BTreeMap<String, serde_json::Value>> {
        let connection = self.lock();
        let mut statement = connection.prepare("SELECT key, value FROM settings")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut values = BTreeMap::new();
        for row in rows {
            let (key, raw) = row?;
            values.insert(key, serde_json::from_str(&raw)?);
        }
        Ok(values)
    }

    pub fn settings_replace(&self, values: &BTreeMap<String, serde_json::Value>) -> CoreResult<()> {
        let mut connection = self.lock();
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM settings", [])?;
        let now = now_millis();
        for (key, value) in values {
            transaction.execute(
                "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
                params![key, serde_json::to_string(value)?, now],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn state_get(&self, key: &str) -> CoreResult<Option<serde_json::Value>> {
        let raw: Option<String> = self
            .lock()
            .query_row("SELECT value FROM app_state WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        raw.map(|value| serde_json::from_str(&value).map_err(CoreError::from))
            .transpose()
    }

    pub fn state_set(&self, key: &str, value: &serde_json::Value) -> CoreResult<()> {
        self.lock().execute(
            "INSERT INTO app_state (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, serde_json::to_string(value)?, now_millis()],
        )?;
        Ok(())
    }

    pub fn record_job(&self, job: &JobSnapshot) -> CoreResult<()> {
        self.lock().execute(
            "INSERT OR REPLACE INTO job_history
                (id, kind, title, state, message, error_code, error_message, created_at, started_at, finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                job.id.to_string(),
                job.kind,
                job.title,
                job.state.as_str(),
                job.message,
                job.error.as_ref().map(|e| e.code.clone()),
                job.error.as_ref().map(|e| e.message.clone()),
                job.created_at,
                job.started_at,
                job.finished_at,
            ],
        )?;
        Ok(())
    }

    pub fn job_history(&self, limit: usize) -> CoreResult<Vec<JobSnapshot>> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT id, kind, title, state, message, error_code, error_message, created_at, started_at, finished_at
             FROM job_history ORDER BY COALESCE(finished_at, created_at) DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            let id: String = row.get(0)?;
            let id = uuid::Uuid::parse_str(&id).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            let state: String = row.get(3)?;
            let error_code: Option<String> = row.get(5)?;
            let error_message: Option<String> = row.get(6)?;
            Ok(JobSnapshot {
                id: JobId(id),
                kind: row.get(1)?,
                title: row.get(2)?,
                state: parse_state(&state),
                progress: None,
                message: row.get(4)?,
                error: error_code.map(|code| ErrorPayload {
                    code,
                    message: error_message.unwrap_or_default(),
                }),
                cancellable: false,
                created_at: row.get(7)?,
                started_at: row.get(8)?,
                finished_at: row.get(9)?,
            })
        })?;
        let jobs = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(jobs)
    }
}

fn parse_state(value: &str) -> JobState {
    match value {
        "succeeded" => JobState::Succeeded,
        "cancelled" => JobState::Cancelled,
        "queued" => JobState::Queued,
        "running" => JobState::Running,
        _ => JobState::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_applied_once_and_idempotent() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(
            db.schema_version().unwrap(),
            MIGRATIONS.last().unwrap().version
        );
        db.migrate().unwrap();
        assert_eq!(
            db.schema_version().unwrap(),
            MIGRATIONS.last().unwrap().version
        );
    }

    #[test]
    fn app_state_round_trips() {
        let db = Database::open_in_memory().unwrap();
        assert!(db.state_get("missing").unwrap().is_none());
        db.state_set("k", &serde_json::json!({"a": 1})).unwrap();
        db.state_set("k", &serde_json::json!({"a": 2})).unwrap();
        assert_eq!(
            db.state_get("k").unwrap(),
            Some(serde_json::json!({"a": 2}))
        );
    }

    #[test]
    fn job_history_is_persisted() {
        let db = Database::open_in_memory().unwrap();
        let job = JobSnapshot {
            id: JobId::new(),
            kind: "tools.detect".into(),
            title: "Detect".into(),
            state: JobState::Failed,
            progress: None,
            message: None,
            error: Some(ErrorPayload {
                code: "io".into(),
                message: "boom".into(),
            }),
            cancellable: false,
            created_at: 1,
            started_at: Some(2),
            finished_at: Some(3),
        };
        db.record_job(&job).unwrap();
        let history = db.job_history(10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, job.id);
        assert_eq!(history[0].state, JobState::Failed);
        assert_eq!(history[0].error.as_ref().unwrap().message, "boom");
    }
}
