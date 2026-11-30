use std::path::PathBuf;

use serde::Serialize;
use tokio::runtime::Handle;

use crate::core::error::CoreResult;
use crate::core::events::EventBus;
use crate::core::jobs::{JobId, JobManager};
use crate::core::logging::{LoggingConfig, LoggingEngine};
use crate::project::ProjectManager;
use crate::storage::settings::{AppSettings, SettingsManager};
use crate::storage::Database;
use crate::tools::{Environment, ToolManager};

#[derive(Debug, Clone)]
pub struct AppCoreConfig {
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub managed_tools_dir: PathBuf,
    pub environment: Environment,
    pub install_global_logger: bool,
    pub echo_logs_to_stderr: bool,
}

impl AppCoreConfig {
    pub fn for_data_dir(data_dir: PathBuf, log_dir: PathBuf) -> Self {
        Self {
            managed_tools_dir: data_dir.join("tools"),
            data_dir,
            log_dir,
            environment: Environment::from_process(),
            install_global_logger: true,
            echo_logs_to_stderr: cfg!(debug_assertions),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub data_dir: String,
    pub database_path: String,
    pub schema_version: u32,
    pub log_file: Option<String>,
    pub default_managed_tools_dir: String,
    pub projects_dir: String,
    pub os: &'static str,
    pub arch: &'static str,
}

#[derive(Clone)]
pub struct AppCore {
    pub bus: EventBus,
    pub database: Database,
    pub jobs: JobManager,
    pub logging: LoggingEngine,
    pub settings: SettingsManager,
    pub tools: ToolManager,
    pub projects: ProjectManager,
    data_dir: PathBuf,
    database_path: PathBuf,
}

impl AppCore {
    pub fn open(config: AppCoreConfig, runtime: Handle) -> CoreResult<Self> {
        let bus = EventBus::default();
        let logging_config = LoggingConfig {
            log_dir: Some(config.log_dir.clone()),
            echo_stderr: config.echo_logs_to_stderr,
            ..LoggingConfig::default()
        };
        let logging = if config.install_global_logger {
            LoggingEngine::init_global(logging_config)?
        } else {
            LoggingEngine::scoped(logging_config)?.0
        };
        logging.attach_bus(bus.clone());
        tracing::info!(version = env!("CARGO_PKG_VERSION"), data_dir = %config.data_dir.display(), "starting DEXFORGE core");

        let database_path = config.data_dir.join("dexforge.db");
        let database = Database::open(&database_path)?;
        let settings = SettingsManager::load(database.clone(), bus.clone())?;
        logging.set_level(settings.get().logging.level)?;
        let jobs = JobManager::new(runtime, bus.clone(), Some(database.clone()));
        let tools = ToolManager::new(
            settings.clone(),
            database.clone(),
            bus.clone(),
            config.environment,
            config.managed_tools_dir,
        );
        let projects = ProjectManager::new(
            &config.data_dir,
            database.clone(),
            bus.clone(),
            jobs.clone(),
            tools.clone(),
        );
        Ok(Self {
            bus,
            database,
            jobs,
            logging,
            settings,
            tools,
            projects,
            data_dir: config.data_dir,
            database_path,
        })
    }

    pub fn update_settings(&self, patch: &serde_json::Value) -> CoreResult<AppSettings> {
        let updated = self.settings.update(patch)?;
        self.logging.set_level(updated.logging.level)?;
        Ok(updated)
    }

    pub fn reset_settings(&self) -> CoreResult<AppSettings> {
        let updated = self.settings.reset()?;
        self.logging.set_level(updated.logging.level)?;
        Ok(updated)
    }

    pub fn start_toolchain_detection(&self) -> JobId {
        let tools = self.tools.clone();
        self.jobs.spawn(
            "toolchain.detect",
            "Detect Android toolchain",
            move |ctx| async move {
                let report = tools.detect(Some(&ctx)).await?;
                Ok(serde_json::json!({
                    "available": report.available,
                    "missing": report.missing,
                    "problems": report.problems,
                }))
            },
        )
    }

    pub fn info(&self) -> AppInfo {
        AppInfo {
            name: "DEXFORGE",
            version: env!("CARGO_PKG_VERSION"),
            data_dir: self.data_dir.display().to_string(),
            database_path: self.database_path.display().to_string(),
            schema_version: self.database.schema_version().unwrap_or_default(),
            log_file: self.logging.log_file().map(|p| p.display().to_string()),
            default_managed_tools_dir: self.tools.default_managed_dir().display().to_string(),
            projects_dir: self.projects.root().display().to_string(),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
        }
    }

    pub fn shutdown(&self) {
        tracing::info!("shutting down; cancelling running jobs");
        self.jobs.cancel_all();
    }
}
