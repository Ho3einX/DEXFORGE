use dexforge_engine::core::logging::{LogLevel, LogRecord};
use dexforge_engine::{AppCore, CoreError};
use tauri::State;

use super::CommandResult;

#[tauri::command]
pub async fn logs_recent(
    core: State<'_, AppCore>,
    limit: Option<usize>,
) -> CommandResult<Vec<LogRecord>> {
    Ok(core.logging.recent(limit.unwrap_or(1000).min(5000)))
}

#[tauri::command]
pub async fn logs_clear(core: State<'_, AppCore>) -> CommandResult<()> {
    core.logging.clear();
    Ok(())
}

#[tauri::command]
pub async fn logs_write(
    core: State<'_, AppCore>,
    level: String,
    message: String,
) -> CommandResult<()> {
    let level = LogLevel::parse(&level).ok_or_else(|| CoreError::InvalidSetting {
        key: "level".into(),
        reason: format!("unknown log level `{level}`"),
    })?;
    let message: String = message.chars().take(4000).collect();
    core.logging.record_frontend(level, &message);
    Ok(())
}
