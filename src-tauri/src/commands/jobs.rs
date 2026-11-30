use dexforge_engine::{AppCore, JobId, JobSnapshot};
use tauri::State;

use super::CommandResult;

#[tauri::command]
pub async fn jobs_list(core: State<'_, AppCore>) -> CommandResult<Vec<JobSnapshot>> {
    Ok(core.jobs.list())
}

#[tauri::command]
pub async fn jobs_cancel(core: State<'_, AppCore>, id: String) -> CommandResult<bool> {
    let id = JobId::parse(&id)?;
    Ok(core.jobs.cancel(id)?)
}

#[tauri::command]
pub async fn jobs_history(
    core: State<'_, AppCore>,
    limit: Option<usize>,
) -> CommandResult<Vec<JobSnapshot>> {
    Ok(core.jobs.history(limit.unwrap_or(100).min(1000))?)
}
