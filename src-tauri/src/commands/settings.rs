use dexforge_engine::storage::settings::AppSettings;
use dexforge_engine::AppCore;
use tauri::State;

use super::CommandResult;

#[tauri::command]
pub async fn settings_get(core: State<'_, AppCore>) -> CommandResult<AppSettings> {
    Ok(core.settings.get())
}

#[tauri::command]
pub async fn settings_update(
    core: State<'_, AppCore>,
    patch: serde_json::Value,
) -> CommandResult<AppSettings> {
    core.update_settings(&patch).map_err(Into::into)
}

#[tauri::command]
pub async fn settings_reset(core: State<'_, AppCore>) -> CommandResult<AppSettings> {
    core.reset_settings().map_err(Into::into)
}
