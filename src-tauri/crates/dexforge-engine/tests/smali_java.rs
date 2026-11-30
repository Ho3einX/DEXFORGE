mod common;

use std::path::Path;
use std::time::Duration;

use common::{build_tiny_apk, config, empty_environment, fixture_tools, synthetic_apk};
use dexforge_engine::project::{GroupId, DISASSEMBLE_JOB_KIND, JAVA_JOB_KIND};
use dexforge_engine::tools::{Environment, ToolId};
use dexforge_engine::{AppCore, JobId, JobSnapshot, JobState};

const MAIN_SMALI: &str = "decoded/smali/com/example/tiny/Main.smali";

fn touch(path: &Path, data: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

async fn wait(core: &AppCore, job: JobId) -> JobSnapshot {
    tokio::time::timeout(Duration::from_secs(600), core.jobs.wait(job))
        .await
        .expect("job finished in time")
        .unwrap()
}

fn fake_decoded_project(core: &AppCore, root: &Path) -> String {
    let apk = root.join("app.apk");
    synthetic_apk(&apk);
    let project = core.projects.import(&apk).unwrap();
    let decoded = project.decoded_dir();
    touch(&decoded.join("apktool.yml"), "version: 3.0.3\n");
    touch(&decoded.join("AndroidManifest.xml"), "<manifest/>\n");
    touch(
        &decoded.join("smali/com/a/A.smali"),
        ".class public Lcom/a/A;\n.super Ljava/lang/Object;\n",
    );
    touch(
        &decoded.join("res/values/strings.xml"),
        "<resources><string name=\"a\">A</string></resources>\n",
    );
    project.id
}

#[tokio::test]
async fn saving_tracks_modified_files_and_guards_them() {
    let root = tempfile::tempdir().unwrap();
    let core = AppCore::open(
        config(root.path(), empty_environment()),
        tokio::runtime::Handle::current(),
    )
    .unwrap();
    let id = fake_decoded_project(&core, root.path());
    let smali = "decoded/smali/com/a/A.smali";

    let opened = core.projects.read_file(&id, smali).unwrap();
    assert!(opened.editable);
    let edited = ".class public Lcom/a/A;\n.super Ljava/lang/Object;\n.field public x:I\n";
    let project = core.projects.write_file(&id, smali, edited).unwrap();
    assert_eq!(project.modified_files, [smali]);
    let project = core
        .projects
        .write_file(&id, "decoded/res/values/strings.xml", "<resources/>\n")
        .unwrap();
    assert_eq!(
        project.modified_files,
        ["decoded/res/values/strings.xml", smali]
    );
    let project = core.projects.write_file(&id, smali, edited).unwrap();
    assert_eq!(project.modified_files.len(), 2);
    assert_eq!(core.projects.open(&id).unwrap().modified_files.len(), 2);
    assert_eq!(
        core.projects
            .read_file(&id, smali)
            .unwrap()
            .content
            .as_deref(),
        Some(edited)
    );

    for bad in [
        "../x.smali",
        "decoded/../../x.smali",
        "project.json",
        "app.apk",
    ] {
        assert_eq!(
            core.projects.write_file(&id, bad, "x").unwrap_err().code(),
            "invalid_input",
            "{bad}"
        );
    }

    let decode = core.projects.start_decode(&id, false).unwrap_err();
    assert_eq!(decode.code(), "edits_would_be_lost");
    assert!(decode.to_string().contains(smali));
    let disassemble = core
        .projects
        .start_disassemble(&id, Some("classes.dex"), false)
        .unwrap_err();
    assert_eq!(disassemble.code(), "edits_would_be_lost");
    assert!(!disassemble.to_string().contains("strings.xml"));
    assert_eq!(
        core.projects
            .start_disassemble(&id, Some("classes7.dex"), true)
            .unwrap_err()
            .code(),
        "invalid_input"
    );

    let job = core.projects.start_disassemble(&id, None, true).unwrap();
    let snapshot = wait(&core, job).await;
    assert_eq!(snapshot.kind, DISASSEMBLE_JOB_KIND);
    assert_eq!(snapshot.state, JobState::Failed);
    assert_eq!(snapshot.error.unwrap().code, "tool_not_found");
    assert_eq!(
        core.projects
            .read_file(&id, smali)
            .unwrap()
            .content
            .as_deref(),
        Some(edited)
    );
    assert_eq!(core.projects.open(&id).unwrap().modified_files.len(), 2);

    let results = core.projects.search(&id, "field public", false).unwrap();
    assert_eq!(results.matches.len(), 1);
    assert_eq!(results.matches[0].path, smali);
    assert_eq!(results.matches[0].line, 3);

    let java = core.projects.start_java(&id, false).unwrap().unwrap();
    let snapshot = wait(&core, java).await;
    assert_eq!(snapshot.kind, JAVA_JOB_KIND);
    assert_eq!(snapshot.error.unwrap().code, "tool_not_found");
    assert!(!core.projects.open(&id).unwrap().java_dir().exists());

    assert_eq!(
        core.projects
            .validate_smali(&id, smali)
            .await
            .unwrap_err()
            .code(),
        "tool_not_found"
    );
    assert_eq!(
        core.projects
            .validate_smali(&id, "decoded/res/values/strings.xml")
            .await
            .unwrap_err()
            .code(),
        "invalid_input"
    );
}

#[tokio::test]
async fn disassembly_requires_a_decoded_project() {
    let root = tempfile::tempdir().unwrap();
    let core = AppCore::open(
        config(root.path(), empty_environment()),
        tokio::runtime::Handle::current(),
    )
    .unwrap();
    let apk = root.path().join("app.apk");
    synthetic_apk(&apk);
    let project = core.projects.import(&apk).unwrap();
    assert_eq!(
        core.projects
            .start_disassemble(&project.id, None, false)
            .unwrap_err()
            .code(),
        "invalid_input"
    );
}

fn tool_ready(core: &AppCore, tool: ToolId) -> bool {
    core.tools
        .last_report()
        .and_then(|report| report.get(tool).map(|status| status.is_usable()))
        .unwrap_or(false)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_baksmali_smali_and_jadx_on_a_generated_apk() {
    let name = "real_baksmali_smali_and_jadx_on_a_generated_apk";
    let tools = match fixture_tools() {
        Ok(tools) => tools,
        Err(reason) => {
            eprintln!("SKIPPED {name}: {reason}");
            return;
        }
    };
    let root = tempfile::tempdir().unwrap();
    let apk = match build_tiny_apk(&tools, root.path()) {
        Ok(apk) => apk,
        Err(reason) => {
            eprintln!("SKIPPED {name}: could not build the fixture APK: {reason}");
            return;
        }
    };
    let core = AppCore::open(
        config(root.path(), Environment::from_process()),
        tokio::runtime::Handle::current(),
    )
    .unwrap();
    core.tools.detect(None).await.unwrap();
    if !tool_ready(&core, ToolId::Apktool) {
        eprintln!("SKIPPED {name}: Apktool is not installed (run npm run tools:fetch and set DEXFORGE_TOOLS_DIR)");
        return;
    }
    let project = core.projects.import(&apk).unwrap();
    let id = project.id.clone();
    let decoded = wait(&core, core.projects.start_decode(&id, false).unwrap()).await;
    assert_eq!(decoded.state, JobState::Succeeded, "{:?}", decoded.error);
    let original = core
        .projects
        .read_file(&id, MAIN_SMALI)
        .unwrap()
        .content
        .unwrap();

    if tool_ready(&core, ToolId::Smali) {
        let valid = core.projects.validate_smali(&id, MAIN_SMALI).await.unwrap();
        assert!(valid.valid, "{:?}", valid.diagnostics);
        let broken = original.replacen("return-object", "bogus-op", 1);
        assert_ne!(broken, original);
        core.projects.write_file(&id, MAIN_SMALI, &broken).unwrap();
        let invalid = core.projects.validate_smali(&id, MAIN_SMALI).await.unwrap();
        assert!(!invalid.valid);
        let line = broken
            .lines()
            .position(|line| line.contains("bogus-op"))
            .unwrap() as u32
            + 1;
        assert_eq!(
            invalid.diagnostics[0].line,
            Some(line),
            "{:?}",
            invalid.diagnostics
        );
        assert!(invalid.diagnostics[0].column.is_some());
    } else {
        eprintln!("SKIPPED {name} (smali validation): Smali is not installed");
        core.projects
            .write_file(&id, MAIN_SMALI, &format!("{original}\n"))
            .unwrap();
    }
    assert_eq!(
        core.projects.open(&id).unwrap().modified_files,
        [MAIN_SMALI]
    );
    let results = core
        .projects
        .search(&id, "lcom/example/tiny/main;", false)
        .unwrap();
    assert!(results
        .matches
        .iter()
        .any(|m| m.path == MAIN_SMALI && m.line == 1));

    if tool_ready(&core, ToolId::Baksmali) {
        assert_eq!(
            core.projects
                .start_disassemble(&id, None, false)
                .unwrap_err()
                .code(),
            "edits_would_be_lost"
        );
        let job = core.projects.start_disassemble(&id, None, true).unwrap();
        let snapshot = wait(&core, job).await;
        assert_eq!(snapshot.state, JobState::Succeeded, "{:?}", snapshot.error);
        let regenerated = core
            .projects
            .read_file(&id, MAIN_SMALI)
            .unwrap()
            .content
            .unwrap();
        assert!(regenerated.contains(".class public Lcom/example/tiny/Main;"));
        assert!(regenerated.contains("return-object"));
        let reopened = core.projects.open(&id).unwrap();
        assert!(reopened.modified_files.is_empty());
        assert!(!reopened.dir().join("smali.partial").exists());
        assert!(!reopened.dir().join("smali.previous").exists());

        let again = core.projects.start_disassemble(&id, None, false).unwrap();
        core.jobs.cancel(again).unwrap();
        assert_eq!(wait(&core, again).await.state, JobState::Cancelled);
        assert!(reopened
            .decoded_dir()
            .join("smali/com/example/tiny/Main.smali")
            .is_file());
    } else {
        eprintln!("SKIPPED {name} (baksmali): Baksmali is not installed");
    }

    if tool_ready(&core, ToolId::Jadx) {
        let job = core
            .projects
            .start_java(&id, false)
            .unwrap()
            .expect("a JADX job");
        let snapshot = wait(&core, job).await;
        assert_eq!(snapshot.state, JobState::Succeeded, "{:?}", snapshot.error);
        let java_path = "java/sources/com/example/tiny/Main.java";
        let java = core.projects.read_file(&id, java_path).unwrap();
        assert!(!java.editable);
        assert_eq!(java.language, "java");
        assert!(java.content.unwrap().contains("public class Main"));
        assert_eq!(
            core.projects
                .write_file(&id, java_path, "x")
                .unwrap_err()
                .code(),
            "invalid_input"
        );
        let tree = core.projects.tree(&id).unwrap();
        let group = tree.iter().find(|g| g.id == GroupId::JavaSources).unwrap();
        assert_eq!(group.nodes[0].path, "java/sources/com");
        let info = core.projects.open(&id).unwrap().java.expect("java info");
        assert_eq!(core.projects.start_java(&id, false).unwrap(), None);

        let forced = core.projects.start_java(&id, true).unwrap().unwrap();
        core.jobs.cancel(forced).unwrap();
        assert_eq!(wait(&core, forced).await.state, JobState::Cancelled);
        assert!(core.projects.read_file(&id, java_path).is_ok());
        assert_eq!(core.projects.open(&id).unwrap().java, Some(info));
    } else {
        eprintln!("SKIPPED {name} (jadx): JADX is not installed");
    }
}
