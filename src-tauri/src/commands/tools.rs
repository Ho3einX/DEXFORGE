use dexforge_engine::storage::settings::AppSettings;
use dexforge_engine::tools::{ToolId, ToolchainReport};
use dexforge_engine::{AppCore, CoreError};
use tauri::State;

use super::CommandResult;

#[tauri::command]
pub async fn tools_report(core: State<'_, AppCore>) -> CommandResult<Option<ToolchainReport>> {
    Ok(core.tools.last_report())
}

#[tauri::command]
pub async fn tools_detect(core: State<'_, AppCore>) -> CommandResult<String> {
    Ok(core.start_toolchain_detection().to_string())
}

#[tauri::command]
pub async fn tools_set_path(
    core: State<'_, AppCore>,
    tool: String,
    path: Option<String>,
) -> CommandResult<AppSettings> {
    let id = ToolId::parse(&tool).ok_or_else(|| CoreError::UnknownTool(tool.clone()))?;
    Ok(core.tools.set_tool_path(id, path.as_deref())?)
}
