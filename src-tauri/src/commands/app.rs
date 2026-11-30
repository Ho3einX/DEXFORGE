use dexforge_engine::core::app::AppInfo;
use dexforge_engine::AppCore;
use tauri::State;

use super::CommandResult;

#[tauri::command]
pub async fn app_info(core: State<'_, AppCore>) -> CommandResult<AppInfo> {
    Ok(core.info())
}
