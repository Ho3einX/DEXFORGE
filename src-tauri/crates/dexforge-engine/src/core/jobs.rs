use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::core::error::{CoreError, CoreResult, ErrorPayload};
use crate::core::events::{AppEvent, EventBus};
use crate::core::time::now_millis;
use crate::storage::Database;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct JobId(pub uuid::Uuid);

impl JobId {
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4())
    }

    pub fn parse(value: &str) -> CoreResult<Self> {
        uuid::Uuid::parse_str(value)
            .map(Self)
            .map_err(|_| CoreError::JobNotFound(value.to_string()))
    }
}

impl Default for JobId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for JobId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSnapshot {
    pub id: JobId,
    pub kind: String,
    pub title: String,
    pub state: JobState,
    pub progress: Option<f32>,
    pub message: Option<String>,
    pub error: Option<ErrorPayload>,
    pub cancellable: bool,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

struct JobEntry {
    snapshot: JobSnapshot,
    token: CancellationToken,
    handle: Option<JoinHandle<()>>,
}

struct Inner {
    runtime: Handle,
    bus: EventBus,
    history: Option<Database>,
    jobs: Mutex<HashMap<JobId, JobEntry>>,
    retained_finished: usize,
}

#[derive(Clone)]
pub struct JobManager {
    inner: Arc<Inner>,
}

#[derive(Clone)]
pub struct JobContext {
    id: JobId,
    token: CancellationToken,
    manager: JobManager,
}

impl JobContext {
    pub fn id(&self) -> JobId {
        self.id
    }

    pub fn token(&self) -> &CancellationToken {
        &self.token
    }

    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    pub fn check_cancelled(&self) -> CoreResult<()> {
        if self.token.is_cancelled() {
            Err(CoreError::Cancelled)
        } else {
            Ok(())
        }
    }

    pub fn progress(&self, fraction: Option<f32>, message: impl Into<String>) {
        let fraction = fraction.map(|value| value.clamp(0.0, 1.0));
        let message = message.into();
        self.manager.update(self.id, |snapshot| {
            if !snapshot.state.is_terminal() {
                snapshot.progress = fraction;
                snapshot.message = Some(message);
            }
        });
    }
}

impl JobManager {
    pub fn new(runtime: Handle, bus: EventBus, history: Option<Database>) -> Self {
        Self {
            inner: Arc::new(Inner {
                runtime,
                bus,
                history,
                jobs: Mutex::new(HashMap::new()),
                retained_finished: 200,
            }),
        }
    }

    pub fn spawn<F, Fut>(&self, kind: &str, title: &str, task: F) -> JobId
    where
        F: FnOnce(JobContext) -> Fut + Send + 'static,
        Fut: Future<Output = CoreResult<serde_json::Value>> + Send + 'static,
    {
        let id = JobId::new();
        let token = CancellationToken::new();
        let snapshot = JobSnapshot {
            id,
            kind: kind.to_string(),
            title: title.to_string(),
            state: JobState::Queued,
            progress: None,
            message: None,
            error: None,
            cancellable: true,
            created_at: now_millis(),
            started_at: None,
            finished_at: None,
        };
        {
            let mut jobs = self.lock();
            jobs.insert(
                id,
                JobEntry {
                    snapshot: snapshot.clone(),
                    token: token.clone(),
                    handle: None,
                },
            );
        }
        self.inner.bus.publish(AppEvent::JobUpdated(snapshot));

        let context = JobContext {
            id,
            token: token.clone(),
            manager: self.clone(),
        };
        let manager = self.clone();
        let handle = self.inner.runtime.spawn(async move {
            manager.update(id, |snapshot| {
                snapshot.state = JobState::Running;
                snapshot.started_at = Some(now_millis());
            });
            tracing::debug!(job = %id, "job started");
            let outcome = tokio::select! {
                biased;
                _ = token.cancelled() => Err(CoreError::Cancelled),
                result = task(context) => result,
            };
            manager.finish(id, outcome);
        });

        if let Some(entry) = self.lock().get_mut(&id) {
            entry.handle = Some(handle);
        }
        id
    }

    pub fn cancel(&self, id: JobId) -> CoreResult<bool> {
        let jobs = self.lock();
        let entry = jobs
            .get(&id)
            .ok_or_else(|| CoreError::JobNotFound(id.to_string()))?;
        if entry.snapshot.state.is_terminal() {
            return Ok(false);
        }
        entry.token.cancel();
        tracing::info!(job = %id, "job cancellation requested");
        Ok(true)
    }

    pub fn cancel_all(&self) {
        for entry in self.lock().values() {
            if !entry.snapshot.state.is_terminal() {
                entry.token.cancel();
            }
        }
    }

    pub fn snapshot(&self, id: JobId) -> CoreResult<JobSnapshot> {
        self.lock()
            .get(&id)
            .map(|entry| entry.snapshot.clone())
            .ok_or_else(|| CoreError::JobNotFound(id.to_string()))
    }

    pub fn list(&self) -> Vec<JobSnapshot> {
        let mut jobs: Vec<JobSnapshot> = self
            .lock()
            .values()
            .map(|entry| entry.snapshot.clone())
            .collect();
        jobs.sort_by_key(|job| std::cmp::Reverse(job.created_at));
        jobs
    }

    pub fn history(&self, limit: usize) -> CoreResult<Vec<JobSnapshot>> {
        match &self.inner.history {
            Some(db) => db.job_history(limit),
            None => Ok(Vec::new()),
        }
    }

    pub async fn wait(&self, id: JobId) -> CoreResult<JobSnapshot> {
        let handle = {
            let mut jobs = self.lock();
            let entry = jobs
                .get_mut(&id)
                .ok_or_else(|| CoreError::JobNotFound(id.to_string()))?;
            entry.handle.take()
        };
        if let Some(handle) = handle {
            handle
                .await
                .map_err(|error| CoreError::Internal(format!("job task panicked: {error}")))?;
        }
        self.snapshot(id)
    }

    fn finish(&self, id: JobId, outcome: CoreResult<serde_json::Value>) {
        let snapshot = self.update(id, |snapshot| {
            snapshot.finished_at = Some(now_millis());
            match &outcome {
                Ok(_) => {
                    snapshot.state = JobState::Succeeded;
                    snapshot.progress = Some(1.0);
                }
                Err(CoreError::Cancelled) => {
                    snapshot.state = JobState::Cancelled;
                    snapshot.message = Some("Cancelled".to_string());
                }
                Err(error) => {
                    snapshot.state = JobState::Failed;
                    snapshot.error = Some(error.payload());
                }
            }
            snapshot.cancellable = false;
        });
        if let Some(snapshot) = snapshot {
            match &outcome {
                Ok(_) => tracing::info!(job = %id, kind = %snapshot.kind, "job succeeded"),
                Err(CoreError::Cancelled) => {
                    tracing::warn!(job = %id, kind = %snapshot.kind, "job cancelled")
                }
                Err(error) => {
                    tracing::error!(job = %id, kind = %snapshot.kind, error = %error, "job failed")
                }
            }
            if let Some(db) = &self.inner.history {
                if let Err(error) = db.record_job(&snapshot) {
                    tracing::warn!(error = %error, "failed to persist job history");
                }
            }
        }
        self.prune();
    }

    fn update<F>(&self, id: JobId, mutate: F) -> Option<JobSnapshot>
    where
        F: FnOnce(&mut JobSnapshot),
    {
        let snapshot = {
            let mut jobs = self.lock();
            let entry = jobs.get_mut(&id)?;
            mutate(&mut entry.snapshot);
            entry.snapshot.clone()
        };
        self.inner
            .bus
            .publish(AppEvent::JobUpdated(snapshot.clone()));
        Some(snapshot)
    }

    fn prune(&self) {
        let mut jobs = self.lock();
        let mut finished: Vec<(JobId, i64)> = jobs
            .values()
            .filter(|entry| entry.snapshot.state.is_terminal())
            .map(|entry| {
                (
                    entry.snapshot.id,
                    entry.snapshot.finished_at.unwrap_or_default(),
                )
            })
            .collect();
        if finished.len() <= self.inner.retained_finished {
            return;
        }
        finished.sort_by_key(|(_, finished_at)| *finished_at);
        let excess = finished.len() - self.inner.retained_finished;
        for (id, _) in finished.into_iter().take(excess) {
            jobs.remove(&id);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<JobId, JobEntry>> {
        self.inner
            .jobs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn manager() -> (JobManager, EventBus) {
        let bus = EventBus::default();
        (JobManager::new(Handle::current(), bus.clone(), None), bus)
    }

    #[tokio::test]
    async fn successful_job_reports_progress_and_completes() {
        let (jobs, bus) = manager();
        let mut events = bus.subscribe();
        let id = jobs.spawn("test", "Successful job", |ctx| async move {
            ctx.progress(Some(0.5), "half way");
            Ok(serde_json::json!({ "done": true }))
        });
        let snapshot = jobs.wait(id).await.unwrap();
        assert_eq!(snapshot.state, JobState::Succeeded);
        assert_eq!(snapshot.progress, Some(1.0));

        let mut saw_progress = false;
        while let Ok(event) = events.try_recv() {
            if let AppEvent::JobUpdated(job) = event {
                if job.progress == Some(0.5) {
                    saw_progress = true;
                }
            }
        }
        assert!(saw_progress, "progress event was not published");
    }

    #[tokio::test]
    async fn cancellation_stops_a_cooperative_job() {
        let (jobs, _) = manager();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let id = jobs.spawn("test", "Cooperative job", |ctx| async move {
            let _ = started_tx.send(());
            loop {
                ctx.check_cancelled()?;
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });
        started_rx.await.unwrap();
        assert!(jobs.cancel(id).unwrap());
        let snapshot = jobs.wait(id).await.unwrap();
        assert_eq!(snapshot.state, JobState::Cancelled);
        assert!(!snapshot.cancellable);
    }

    #[tokio::test]
    async fn cancellation_interrupts_a_job_that_never_checks() {
        let (jobs, _) = manager();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let id = jobs.spawn("test", "Blocking job", |_ctx| async move {
            let _ = started_tx.send(());
            tokio::time::sleep(Duration::from_secs(3600)).await;
            Ok(serde_json::Value::Null)
        });
        started_rx.await.unwrap();
        jobs.cancel(id).unwrap();
        let snapshot = tokio::time::timeout(Duration::from_secs(5), jobs.wait(id))
            .await
            .expect("cancelled job did not stop")
            .unwrap();
        assert_eq!(snapshot.state, JobState::Cancelled);
    }

    #[tokio::test]
    async fn failed_job_carries_structured_error() {
        let (jobs, _) = manager();
        let id = jobs.spawn("test", "Failing job", |_ctx| async move {
            Err(CoreError::ToolNotFound {
                tool: "jadx".into(),
            })
        });
        let snapshot = jobs.wait(id).await.unwrap();
        assert_eq!(snapshot.state, JobState::Failed);
        let error = snapshot.error.unwrap();
        assert_eq!(error.code, "tool_not_found");
        assert!(error.message.contains("jadx"));
    }

    #[tokio::test]
    async fn cancelling_a_finished_job_is_a_no_op() {
        let (jobs, _) = manager();
        let id = jobs.spawn("test", "Quick job", |_ctx| async move {
            Ok(serde_json::Value::Null)
        });
        jobs.wait(id).await.unwrap();
        assert!(!jobs.cancel(id).unwrap());
        assert!(matches!(
            jobs.cancel(JobId::new()),
            Err(CoreError::JobNotFound(_))
        ));
    }
}
