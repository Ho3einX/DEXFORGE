use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::error::{CoreError, CoreResult};
use crate::core::events::{AppEvent, EventBus};
use crate::core::logging::LogLevel;
use crate::storage::Database;
use crate::tools::ToolId;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct EditorSettings {
    pub font_family: String,
    pub font_size: u32,
    pub tab_size: u32,
    pub word_wrap: bool,
    pub minimap: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_family: "JetBrains Mono, Cascadia Code, Consolas, monospace".to_string(),
            font_size: 13,
            tab_size: 4,
            word_wrap: false,
            minimap: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ToolchainSettings {
    pub java_home: Option<String>,
    pub android_sdk_root: Option<String>,
    pub managed_tools_dir: Option<String>,
    pub tool_paths: BTreeMap<String, String>,
    pub process_timeout_secs: u64,
    pub detect_on_startup: bool,
}

impl Default for ToolchainSettings {
    fn default() -> Self {
        Self {
            java_home: None,
            android_sdk_root: None,
            managed_tools_dir: None,
            tool_paths: BTreeMap::new(),
            process_timeout_secs: 60,
            detect_on_startup: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct LoggingSettings {
    pub level: LogLevel,
}

impl Default for LoggingSettings {
    fn default() -> Self {
        Self {
            level: LogLevel::Info,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct AppSettings {
    pub editor: EditorSettings,
    pub toolchain: ToolchainSettings,
    pub logging: LoggingSettings,
}

impl AppSettings {
    pub fn validate(&self) -> CoreResult<()> {
        let invalid = |key: &str, reason: String| {
            Err(CoreError::InvalidSetting {
                key: key.to_string(),
                reason,
            })
        };
        if !(8..=40).contains(&self.editor.font_size) {
            return invalid("editor.fontSize", "must be between 8 and 40".into());
        }
        if !(1..=16).contains(&self.editor.tab_size) {
            return invalid("editor.tabSize", "must be between 1 and 16".into());
        }
        if self.editor.font_family.trim().is_empty() {
            return invalid("editor.fontFamily", "must not be empty".into());
        }
        if !(5..=3600).contains(&self.toolchain.process_timeout_secs) {
            return invalid(
                "toolchain.processTimeoutSecs",
                "must be between 5 and 3600 seconds".into(),
            );
        }
        for (key, value) in [
            ("toolchain.javaHome", &self.toolchain.java_home),
            ("toolchain.androidSdkRoot", &self.toolchain.android_sdk_root),
            (
                "toolchain.managedToolsDir",
                &self.toolchain.managed_tools_dir,
            ),
        ] {
            if matches!(value, Some(path) if path.trim().is_empty()) {
                return invalid(key, "must be a path or unset".into());
            }
        }
        for (tool, path) in &self.toolchain.tool_paths {
            if ToolId::parse(tool).is_none() {
                return invalid("toolchain.toolPaths", format!("unknown tool `{tool}`"));
            }
            if path.trim().is_empty() {
                return invalid(
                    &format!("toolchain.toolPaths.{tool}"),
                    "must be a path; remove the entry to use automatic detection".into(),
                );
            }
        }
        Ok(())
    }

    fn to_sections(&self) -> CoreResult<BTreeMap<String, Value>> {
        let mut sections = BTreeMap::new();
        if let Value::Object(map) = serde_json::to_value(self)? {
            for (key, value) in map {
                sections.insert(key, value);
            }
        }
        Ok(sections)
    }
}

pub fn merge_patch(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(target_map), Value::Object(patch_map)) => {
            for (key, patch_value) in patch_map {
                if patch_value.is_null() {
                    target_map.remove(key);
                } else {
                    let entry = target_map.entry(key.clone()).or_insert(Value::Null);
                    merge_patch(entry, patch_value);
                }
            }
        }
        (target, patch) => *target = patch.clone(),
    }
}

#[derive(Clone)]
pub struct SettingsManager {
    database: Database,
    current: Arc<RwLock<AppSettings>>,
    bus: EventBus,
}

impl SettingsManager {
    pub fn load(database: Database, bus: EventBus) -> CoreResult<Self> {
        let stored = database.settings_all()?;
        let mut document = serde_json::to_value(AppSettings::default())?;
        for (section, value) in stored {
            let mut candidate = document.clone();
            merge_patch(
                &mut candidate,
                &serde_json::json!({ section.clone(): value }),
            );
            match serde_json::from_value::<AppSettings>(candidate.clone()) {
                Ok(parsed) if parsed.validate().is_ok() => document = candidate,
                _ => {
                    tracing::warn!(section = %section, "ignoring invalid stored settings section; defaults are used")
                }
            }
        }
        let settings: AppSettings = serde_json::from_value(document)?;
        Ok(Self {
            database,
            current: Arc::new(RwLock::new(settings)),
            bus,
        })
    }

    pub fn get(&self) -> AppSettings {
        self.current
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn update(&self, patch: &Value) -> CoreResult<AppSettings> {
        if !patch.is_object() {
            return Err(CoreError::InvalidSetting {
                key: "<root>".into(),
                reason: "settings patch must be a JSON object".into(),
            });
        }
        let mut document = serde_json::to_value(self.get())?;
        merge_patch(&mut document, patch);
        let updated: AppSettings =
            serde_json::from_value(document).map_err(|error| CoreError::InvalidSetting {
                key: "<patch>".into(),
                reason: error.to_string(),
            })?;
        self.commit(updated)
    }

    pub fn replace(&self, settings: AppSettings) -> CoreResult<AppSettings> {
        self.commit(settings)
    }

    pub fn reset(&self) -> CoreResult<AppSettings> {
        self.commit(AppSettings::default())
    }

    fn commit(&self, settings: AppSettings) -> CoreResult<AppSettings> {
        settings.validate()?;
        self.database.settings_replace(&settings.to_sections()?)?;
        *self.current.write().unwrap_or_else(|p| p.into_inner()) = settings.clone();
        tracing::info!("settings updated");
        self.bus
            .publish(AppEvent::SettingsChanged(settings.clone()));
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn manager(db: &Database) -> SettingsManager {
        SettingsManager::load(db.clone(), EventBus::default()).unwrap()
    }

    #[test]
    fn defaults_are_valid() {
        AppSettings::default().validate().unwrap();
    }

    #[test]
    fn settings_persist_across_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dexforge.db");
        {
            let db = Database::open(&path).unwrap();
            let settings = manager(&db);
            settings
                .update(&json!({
                    "editor": { "fontSize": 16, "wordWrap": true },
                    "toolchain": { "toolPaths": { "jadx": "/opt/jadx/bin/jadx" }, "javaHome": "/opt/jdk" },
                    "logging": { "level": "debug" }
                }))
                .unwrap();
        }
        let db = Database::open(&path).unwrap();
        let reloaded = manager(&db).get();
        assert_eq!(reloaded.editor.font_size, 16);
        assert!(reloaded.editor.word_wrap);
        assert_eq!(reloaded.editor.tab_size, EditorSettings::default().tab_size);
        assert_eq!(
            reloaded.toolchain.tool_paths.get("jadx").unwrap(),
            "/opt/jadx/bin/jadx"
        );
        assert_eq!(reloaded.toolchain.java_home.as_deref(), Some("/opt/jdk"));
        assert_eq!(reloaded.logging.level, LogLevel::Debug);
    }

    #[test]
    fn null_in_patch_clears_values() {
        let db = Database::open_in_memory().unwrap();
        let settings = manager(&db);
        settings
            .update(&json!({ "toolchain": { "javaHome": "/jdk", "toolPaths": { "apktool": "/a.jar" } } }))
            .unwrap();
        let cleared = settings
            .update(&json!({ "toolchain": { "javaHome": null, "toolPaths": { "apktool": null } } }))
            .unwrap();
        assert!(cleared.toolchain.java_home.is_none());
        assert!(cleared.toolchain.tool_paths.is_empty());
    }

    #[test]
    fn invalid_updates_are_rejected_and_not_persisted() {
        let db = Database::open_in_memory().unwrap();
        let settings = manager(&db);
        let error = settings
            .update(&json!({ "editor": { "fontSize": 300 } }))
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidSetting { .. }));
        assert!(settings
            .update(&json!({ "editor": { "fontSzie": 12 } }))
            .is_err());
        assert!(settings
            .update(&json!({ "toolchain": { "toolPaths": { "ida": "/x" } } }))
            .is_err());
        assert!(settings.update(&json!([1, 2])).is_err());
        assert_eq!(settings.get(), AppSettings::default());
        assert!(manager(&db).get() == AppSettings::default());
    }

    #[test]
    fn corrupt_stored_section_falls_back_to_defaults() {
        let db = Database::open_in_memory().unwrap();
        let mut sections = BTreeMap::new();
        sections.insert("editor".to_string(), json!({ "fontSize": "huge" }));
        sections.insert("logging".to_string(), json!({ "level": "warn" }));
        db.settings_replace(&sections).unwrap();
        let loaded = manager(&db).get();
        assert_eq!(loaded.editor, EditorSettings::default());
        assert_eq!(loaded.logging.level, LogLevel::Warn);
    }

    #[test]
    fn reset_restores_defaults_and_publishes() {
        let db = Database::open_in_memory().unwrap();
        let bus = EventBus::default();
        let mut events = bus.subscribe();
        let settings = SettingsManager::load(db, bus).unwrap();
        settings
            .update(&json!({ "editor": { "fontSize": 20 } }))
            .unwrap();
        settings.reset().unwrap();
        assert_eq!(settings.get(), AppSettings::default());
        let mut changes = 0;
        while let Ok(event) = events.try_recv() {
            if matches!(event, AppEvent::SettingsChanged(_)) {
                changes += 1;
            }
        }
        assert_eq!(changes, 2);
    }
}
