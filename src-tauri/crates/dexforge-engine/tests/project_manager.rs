mod common;

use std::time::Duration;

use common::{build_tiny_apk, config, empty_environment, fixture_tools, synthetic_apk};
use dexforge_engine::project::{FileKind, GroupId, DECODE_JOB_KIND};
use dexforge_engine::tools::Environment;
use dexforge_engine::{AppCore, AppEvent, JobState};

#[tokio::test]
async fn imports_lists_and_reopens_a_project() {
    let root = tempfile::tempdir().unwrap();
    let apk = root.path().join("Sample App.apk");
    synthetic_apk(&apk);

    let core = AppCore::open(
        config(root.path(), empty_environment()),
        tokio::runtime::Handle::current(),
    )
    .unwrap();
    assert_eq!(core.info().schema_version, 3);
    let project = core.projects.import(&apk).unwrap();
    assert_eq!(project.name, "Sample App");
    assert!(project.id.starts_with("Sample-App-"));
    assert_eq!(project.apk.dex_files.len(), 1);
    let header = project.apk.dex_files[0].header.as_ref().unwrap();
    assert_eq!((header.version.as_str(), header.class_defs), ("035", 5));
    assert_eq!(project.apk.native_abis[0].abi, "arm64-v8a");
    assert_eq!(project.apk.assets.count, 1);
    assert_eq!(project.apk.resources.count, 1);
    assert!(project.apk_path().is_file());
    assert!(project.decoded_at.is_none());

    let tree = core.projects.tree(&project.id).unwrap();
    let original = tree.iter().find(|g| g.id == GroupId::Original).unwrap();
    assert_eq!(original.nodes[0].path, project.apk_file);
    let content = core
        .projects
        .read_file(&project.id, &project.apk_file)
        .unwrap();
    assert_eq!(content.kind, FileKind::Binary);
    drop(core);

    let reopened = AppCore::open(
        config(root.path(), empty_environment()),
        tokio::runtime::Handle::current(),
    )
    .unwrap();
    let recent = reopened.projects.recent().unwrap();
    assert_eq!(recent.len(), 1);
    assert!(recent[0].available);
    assert_eq!(reopened.projects.open(&project.id).unwrap(), project);

    std::fs::remove_dir_all(project.dir()).unwrap();
    assert!(!reopened.projects.recent().unwrap()[0].available);
    assert_eq!(
        reopened.projects.open(&project.id).unwrap_err().code(),
        "project_not_found"
    );
    assert!(reopened.projects.remove_recent(&project.id).unwrap());
    assert!(reopened.projects.recent().unwrap().is_empty());
}

#[tokio::test]
async fn rejects_files_that_are_not_apks() {
    let root = tempfile::tempdir().unwrap();
    let core = AppCore::open(
        config(root.path(), empty_environment()),
        tokio::runtime::Handle::current(),
    )
    .unwrap();
    let text = root.path().join("notes.apk");
    std::fs::write(&text, "plain text").unwrap();
    assert_eq!(
        core.projects.import(&text).unwrap_err().code(),
        "invalid_apk"
    );
    assert_eq!(
        core.projects
            .import(&root.path().join("missing.apk"))
            .unwrap_err()
            .code(),
        "path_not_found"
    );
    assert!(
        !core.projects.root().exists()
            || std::fs::read_dir(core.projects.root())
                .unwrap()
                .next()
                .is_none()
    );
    assert!(core.projects.recent().unwrap().is_empty());
}

#[tokio::test]
async fn decode_without_apktool_points_to_the_toolchain_manager() {
    let root = tempfile::tempdir().unwrap();
    let apk = root.path().join("app.apk");
    synthetic_apk(&apk);
    let core = AppCore::open(
        config(root.path(), empty_environment()),
        tokio::runtime::Handle::current(),
    )
    .unwrap();
    let project = core.projects.import(&apk).unwrap();
    let job = core.projects.start_decode(&project.id, false).unwrap();
    let snapshot = tokio::time::timeout(Duration::from_secs(60), core.jobs.wait(job))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.kind, DECODE_JOB_KIND);
    assert_eq!(snapshot.state, JobState::Failed);
    let error = snapshot.error.unwrap();
    assert_eq!(error.code, "tool_not_found");
    assert!(error.message.contains("apktool"));
    assert!(error.message.contains("Toolchain Manager"));
    assert!(!project.decoded_dir().exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_apktool_decodes_a_generated_apk() {
    let tools = match fixture_tools() {
        Ok(tools) => tools,
        Err(reason) => {
            eprintln!("SKIPPED real_apktool_decodes_a_generated_apk: {reason}");
            return;
        }
    };
    let root = tempfile::tempdir().unwrap();
    let apk = match build_tiny_apk(&tools, root.path()) {
        Ok(apk) => apk,
        Err(reason) => {
            eprintln!("SKIPPED real_apktool_decodes_a_generated_apk: could not build the fixture APK: {reason}");
            return;
        }
    };

    let core = AppCore::open(
        config(root.path(), Environment::from_process()),
        tokio::runtime::Handle::current(),
    )
    .unwrap();
    let report = core.tools.detect(None).await.unwrap();
    if !report
        .get(dexforge_engine::tools::ToolId::Apktool)
        .is_some_and(|status| status.is_usable())
    {
        eprintln!("SKIPPED real_apktool_decodes_a_generated_apk: Apktool is not installed (run npm run tools:fetch and set DEXFORGE_TOOLS_DIR)");
        return;
    }

    let project = core.projects.import(&apk).unwrap();
    let header = project.apk.dex_files[0].header.clone().unwrap();
    assert_eq!(header.version, "035");
    assert_eq!(header.class_defs, 1);

    let mut events = core.bus.subscribe();
    let job = core.projects.start_decode(&project.id, false).unwrap();
    assert_eq!(core.projects.start_decode(&project.id, false).unwrap(), job);
    let snapshot = tokio::time::timeout(Duration::from_secs(600), core.jobs.wait(job))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.state, JobState::Succeeded, "{:?}", snapshot.error);

    let mut updated_event = None;
    while let Ok(event) = events.try_recv() {
        if let AppEvent::ProjectUpdated(updated) = event {
            updated_event = Some(*updated);
        }
    }
    let decoded = core.projects.open(&project.id).unwrap();
    assert_eq!(updated_event.as_ref(), Some(&decoded));
    assert!(decoded.decoded_at.is_some());
    let manifest = decoded.manifest.clone().expect("manifest parsed");
    assert_eq!(manifest.package_name.as_deref(), Some("com.example.tiny"));
    assert_eq!(manifest.version_name.as_deref(), Some("1.2.3"));
    assert_eq!(manifest.version_code.as_deref(), Some("7"));
    assert_eq!(manifest.min_sdk.as_deref(), Some("21"));
    assert_eq!(manifest.target_sdk.as_deref(), Some("34"));
    assert_eq!(manifest.permissions, ["android.permission.INTERNET"]);

    let tree = core.projects.tree(&project.id).unwrap();
    let smali = tree.iter().find(|g| g.id == GroupId::Smali).unwrap();
    assert_eq!(smali.nodes[0].name, "smali");
    let main = core
        .projects
        .read_file(&project.id, "decoded/smali/com/example/tiny/Main.smali")
        .unwrap();
    assert_eq!(main.kind, FileKind::Text);
    assert!(main
        .content
        .unwrap()
        .contains(".class public Lcom/example/tiny/Main;"));
    let strings = core
        .projects
        .read_file(&project.id, "decoded/res/values/strings.xml")
        .unwrap();
    assert!(strings.content.unwrap().contains("Tiny"));

    let again = core.projects.start_decode(&project.id, false).unwrap();
    assert_ne!(again, job);
    core.jobs.cancel(again).unwrap();
    let cancelled = core.jobs.wait(again).await.unwrap();
    assert_eq!(cancelled.state, JobState::Cancelled);
    assert!(decoded.decoded_dir().join("AndroidManifest.xml").is_file());
}
