use serde::Serialize;
use tokio::sync::broadcast;

use crate::core::jobs::JobSnapshot;
use crate::core::logging::LogRecord;
use crate::project::Project;
use crate::storage::settings::AppSettings;
use crate::tools::ToolchainReport;

pub const EVENT_CHANNEL: &str = "dexforge://event";

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum AppEvent {
    JobUpdated(JobSnapshot),
    Log(LogRecord),
    ToolchainUpdated(ToolchainReport),
    SettingsChanged(AppSettings),
    ProjectUpdated(Box<Project>),
}

#[derive(Clone)]
pub struct EventBus {
    sender: broadcast::Sender<AppEvent>,
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity.max(16));
        Self { sender }
    }

    pub fn publish(&self, event: AppEvent) {
        let _ = self.sender.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AppEvent> {
        self.sender.subscribe()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new(1024)
    }
}
