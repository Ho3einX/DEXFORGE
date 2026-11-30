use std::path::PathBuf;

use dexforge_engine::project::{FileContent, Project, TreeGroup};
use dexforge_engine::storage::RecentProject;
use dexforge_engine::{AppCore, CoreError, CoreResult};
use serde::Serialize;
use tauri::State;

use super::CommandResult;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedProject {
    project: Project,
    decode_job: String,
}

fn logged<T>(action: &str, result: CoreResult<T>) -> CommandResult<T> {
    result.map_err(|error| {
        tracing::error!(code = error.code(), error = %error, "{action} failed");
        error.payload()
    })
}

async fn blocking<T, F>(core: &AppCore, task: F) -> CoreResult<T>
where
    T: Send + 'static,
    F: FnOnce(AppCore) -> CoreResult<T> + Send + 'static,
{
    let core = core.clone();
    tokio::task::spawn_blocking(move || task(core))
        .await
        .map_err(|error| CoreError::Internal(format!("background task failed: {error}")))?
}

#[tauri::command]
pub async fn project_import(
    core: State<'_, AppCore>,
    path: String,
) -> CommandResult<ImportedProject> {
    let result = blocking(&core, move |core| {
        let project = core.projects.import(&PathBuf::from(path))?;
        let job = core.projects.start_decode(&project.id)?;
        Ok(ImportedProject {
            project,
            decode_job: job.to_string(),
        })
    })
    .await;
    logged("importing the APK", result)
}

#[tauri::command]
pub async fn project_open(core: State<'_, AppCore>, id: String) -> CommandResult<Project> {
    let result = blocking(&core, move |core| core.projects.open(&id)).await;
    logged("opening the project", result)
}

#[tauri::command]
pub async fn project_recent(core: State<'_, AppCore>) -> CommandResult<Vec<RecentProject>> {
    logged("listing recent projects", core.projects.recent())
}

#[tauri::command]
pub async fn project_remove_recent(core: State<'_, AppCore>, id: String) -> CommandResult<bool> {
    logged(
        "removing the recent project",
        core.projects.remove_recent(&id),
    )
}

#[tauri::command]
pub async fn project_decode(core: State<'_, AppCore>, id: String) -> CommandResult<String> {
    let result = core.projects.start_decode(&id).map(|job| job.to_string());
    logged("starting Apktool", result)
}

#[tauri::command]
pub async fn project_tree(core: State<'_, AppCore>, id: String) -> CommandResult<Vec<TreeGroup>> {
    let result = blocking(&core, move |core| core.projects.tree(&id)).await;
    logged("listing project files", result)
}

#[tauri::command]
pub async fn project_read_file(
    core: State<'_, AppCore>,
    id: String,
    path: String,
) -> CommandResult<FileContent> {
    let result = blocking(&core, move |core| core.projects.read_file(&id, &path)).await;
    logged("reading the file", result)
}
