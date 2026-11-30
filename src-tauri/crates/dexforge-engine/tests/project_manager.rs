use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use dexforge_engine::project::{FileKind, GroupId, DECODE_JOB_KIND};
use dexforge_engine::tools::Environment;
use dexforge_engine::{AppCore, AppCoreConfig, AppEvent, JobState};
use zip::write::SimpleFileOptions;

fn config(root: &Path, environment: Environment) -> AppCoreConfig {
    AppCoreConfig {
        data_dir: root.join("data"),
        log_dir: root.join("logs"),
        managed_tools_dir: root.join("data/tools"),
        environment,
        install_global_logger: false,
        echo_logs_to_stderr: false,
    }
}

fn empty_environment() -> Environment {
    Environment::from_pairs([("PATH", "")], cfg!(windows))
}

fn dex_header(class_defs: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x70];
    bytes[0..8].copy_from_slice(b"dex\n035\0");
    bytes[0x20..0x24].copy_from_slice(&0x70u32.to_le_bytes());
    bytes[0x24..0x28].copy_from_slice(&0x70u32.to_le_bytes());
    bytes[0x28..0x2c].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    bytes[0x60..0x64].copy_from_slice(&class_defs.to_le_bytes());
    bytes
}

fn synthetic_apk(path: &Path) {
    let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
    let entries: [(&str, Vec<u8>); 5] = [
        ("AndroidManifest.xml", vec![3, 0, 8, 0, 0, 0]),
        ("classes.dex", dex_header(5)),
        ("lib/arm64-v8a/libnative.so", vec![0x7f, b'E', b'L', b'F']),
        ("assets/config.json", b"{}".to_vec()),
        ("res/raw/data.txt", b"data".to_vec()),
    ];
    for (name, data) in entries {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap();
}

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
    let job = core.projects.start_decode(&project.id).unwrap();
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

struct FixtureTools {
    javac: PathBuf,
    d8: PathBuf,
    aapt2: PathBuf,
    android_jar: PathBuf,
}

fn executable(dir: &Path, name: &str, windows_suffix: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        format!("{name}{windows_suffix}")
    } else {
        name.to_string()
    };
    let path = dir.join(file);
    path.is_file().then_some(path)
}

fn newest_child(dir: &Path) -> Option<PathBuf> {
    let mut children: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    children.sort();
    children.pop()
}

fn fixture_tools() -> Result<FixtureTools, String> {
    let java_home = std::env::var_os("JAVA_HOME").ok_or("JAVA_HOME is not set")?;
    let javac = executable(&PathBuf::from(java_home).join("bin"), "javac", ".exe")
        .ok_or("javac was not found in JAVA_HOME")?;
    let sdk = std::env::var_os("ANDROID_HOME")
        .or_else(|| std::env::var_os("ANDROID_SDK_ROOT"))
        .map(PathBuf::from)
        .ok_or("ANDROID_HOME is not set")?;
    let build_tools =
        newest_child(&sdk.join("build-tools")).ok_or("no Android build-tools installed")?;
    let platform = newest_child(&sdk.join("platforms")).ok_or("no Android platform installed")?;
    Ok(FixtureTools {
        javac,
        d8: executable(&build_tools, "d8", ".bat").ok_or("d8 was not found")?,
        aapt2: executable(&build_tools, "aapt2", ".exe").ok_or("aapt2 was not found")?,
        android_jar: Some(platform.join("android.jar"))
            .filter(|jar| jar.is_file())
            .ok_or("android.jar was not found")?,
    })
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|error| format!("{command:?} could not start: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{command:?} failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

fn build_tiny_apk(tools: &FixtureTools, work: &Path) -> Result<PathBuf, String> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-apk");
    let classes = work.join("classes");
    run(Command::new(&tools.javac)
        .args(["--release", "8", "-d"])
        .arg(&classes)
        .arg(fixture.join("Main.java")))?;
    run(Command::new(&tools.d8)
        .args(["--min-api", "21", "--output"])
        .arg(work)
        .arg(classes.join("com/example/tiny/Main.class")))?;
    let compiled = work.join("res.zip");
    run(Command::new(&tools.aapt2)
        .args(["compile", "--dir"])
        .arg(fixture.join("res"))
        .arg("-o")
        .arg(&compiled))?;
    let linked = work.join("linked.apk");
    run(Command::new(&tools.aapt2)
        .arg("link")
        .arg("-o")
        .arg(&linked)
        .arg("-I")
        .arg(&tools.android_jar)
        .arg("--manifest")
        .arg(fixture.join("AndroidManifest.xml"))
        .arg(&compiled))?;

    let apk = work.join("tiny.apk");
    let mut source = zip::ZipArchive::new(File::open(&linked).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let mut writer = zip::ZipWriter::new(File::create(&apk).map_err(|e| e.to_string())?);
    for index in 0..source.len() {
        let entry = source.by_index_raw(index).map_err(|e| e.to_string())?;
        writer.raw_copy_file(entry).map_err(|e| e.to_string())?;
    }
    writer
        .start_file("classes.dex", SimpleFileOptions::default())
        .map_err(|e| e.to_string())?;
    writer
        .write_all(&std::fs::read(work.join("classes.dex")).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(apk)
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
    let job = core.projects.start_decode(&project.id).unwrap();
    assert_eq!(core.projects.start_decode(&project.id).unwrap(), job);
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

    let again = core.projects.start_decode(&project.id).unwrap();
    assert_ne!(again, job);
    core.jobs.cancel(again).unwrap();
    let cancelled = core.jobs.wait(again).await.unwrap();
    assert_eq!(cancelled.state, JobState::Cancelled);
    assert!(decoded.decoded_dir().join("AndroidManifest.xml").is_file());
}
