use std::time::Duration;

use dexforge_engine::tools::{Environment, ToolState};
use dexforge_engine::{AppCore, AppCoreConfig, AppEvent, JobState};

fn config(root: &std::path::Path) -> AppCoreConfig {
    AppCoreConfig {
        data_dir: root.join("data"),
        log_dir: root.join("logs"),
        managed_tools_dir: root.join("data/tools"),
        environment: Environment::from_pairs([("PATH", "")], cfg!(windows)),
        install_global_logger: false,
        echo_logs_to_stderr: false,
    }
}

#[tokio::test]
async fn core_runs_detection_as_a_job_and_persists_everything() {
    let root = tempfile::tempdir().unwrap();
    let core = AppCore::open(config(root.path()), tokio::runtime::Handle::current()).unwrap();
    let mut events = core.bus.subscribe();

    let info = core.info();
    assert_eq!(info.schema_version, 3);
    assert!(info.database_path.ends_with("dexforge.db"));

    let id = core.start_toolchain_detection();
    let job = tokio::time::timeout(Duration::from_secs(30), core.jobs.wait(id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.state, JobState::Succeeded);

    let report = core.tools.last_report().expect("report cached");
    assert!(report
        .tools
        .iter()
        .all(|tool| tool.state == ToolState::Missing));

    let mut saw_toolchain_event = false;
    while let Ok(event) = events.try_recv() {
        if matches!(event, AppEvent::ToolchainUpdated(_)) {
            saw_toolchain_event = true;
        }
    }
    assert!(saw_toolchain_event);

    let history = core.jobs.history(10).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, id);

    core.update_settings(&serde_json::json!({ "logging": { "level": "debug" } }))
        .unwrap();
    drop(core);

    let reopened = AppCore::open(config(root.path()), tokio::runtime::Handle::current()).unwrap();
    assert!(reopened.tools.last_report().is_some());
    assert_eq!(reopened.jobs.history(10).unwrap().len(), 1);
    assert_eq!(
        reopened.settings.get().logging.level,
        dexforge_engine::core::logging::LogLevel::Debug
    );
}
