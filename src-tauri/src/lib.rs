mod commands;

use dexforge_engine::core::events::EVENT_CHANNEL;
use dexforge_engine::{AppCore, AppCoreConfig};
use tauri::{Emitter, Manager, RunEvent};
use tokio::sync::broadcast::error::RecvError;

fn start_event_bridge(app: &tauri::AppHandle, core: &AppCore) {
    let mut receiver = core.bus.subscribe();
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match receiver.recv().await {
                Ok(event) => {
                    if let Err(error) = handle.emit(EVENT_CHANNEL, &event) {
                        eprintln!("failed to emit event to frontend: {error}");
                    }
                }
                Err(RecvError::Lagged(skipped)) => {
                    eprintln!("event bridge lagged; {skipped} events were dropped");
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let log_dir = app.path().app_log_dir()?;
            let core = tauri::async_runtime::block_on(async move {
                AppCore::open(
                    AppCoreConfig::for_data_dir(data_dir, log_dir),
                    tokio::runtime::Handle::current(),
                )
            })
            .map_err(|error| Box::new(error) as Box<dyn std::error::Error>)?;
            start_event_bridge(app.handle(), &core);
            if core.settings.get().toolchain.detect_on_startup {
                core.start_toolchain_detection();
            }
            app.manage(core);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::settings::settings_get,
            commands::settings::settings_update,
            commands::settings::settings_reset,
            commands::tools::tools_report,
            commands::tools::tools_detect,
            commands::tools::tools_set_path,
            commands::jobs::jobs_list,
            commands::jobs::jobs_cancel,
            commands::jobs::jobs_history,
            commands::logs::logs_recent,
            commands::logs::logs_clear,
            commands::logs::logs_write,
            commands::projects::project_import,
            commands::projects::project_open,
            commands::projects::project_recent,
            commands::projects::project_remove_recent,
            commands::projects::project_decode,
            commands::projects::project_tree,
            commands::projects::project_read_file,
            commands::projects::project_write_file,
            commands::projects::project_disassemble,
            commands::projects::project_decompile_java,
            commands::projects::project_validate_smali,
            commands::projects::project_search,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build the DEXFORGE application");

    app.run(|handle, event| {
        if let RunEvent::ExitRequested { .. } = event {
            if let Some(core) = handle.try_state::<AppCore>() {
                core.shutdown();
            }
        }
    });
}
