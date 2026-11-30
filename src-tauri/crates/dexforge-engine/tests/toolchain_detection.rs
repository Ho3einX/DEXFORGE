#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dexforge_engine::storage::settings::ToolchainSettings;
use dexforge_engine::tools::{
    detect_tool, detect_toolchain, Environment, Launcher, SearchContext, ToolId, ToolSource,
    ToolState,
};
use tokio_util::sync::CancellationToken;

fn script(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn fake_java(home: &Path, version: &str) -> PathBuf {
    let java = home.join("bin/java");
    script(
        &java,
        &format!(
            r#"if [ "$1" = "-version" ]; then echo 'openjdk version "{version}" 2024-01-01' 1>&2; exit 0; fi
if [ "$1" = "-cp" ] && [ "$3" = "jadx.cli.JadxCLI" ]; then
  echo "1.5.7"
  exit 0
fi
if [ "$1" = "-jar" ]; then
  case "$2" in
    *jadx*) echo "jadx-gui would open a window" ; exit 1 ;;
    *baksmali*) echo "baksmali 3.0.10 (http://smali.org)" ;;
    *smali*) echo "smali 3.0.10 (http://smali.org)" ;;
    *apktool*) echo "3.0.3" ;;
    *) echo "unknown jar" ; exit 1 ;;
  esac
  exit 0
fi
exit 2"#
        ),
    );
    java
}

fn context(settings: ToolchainSettings, managed: &Path, env: Environment) -> SearchContext {
    SearchContext::build(&settings, managed, &env)
}

#[tokio::test]
async fn detects_a_complete_toolchain_from_managed_dir_and_sdk() {
    let root = tempfile::tempdir().unwrap();
    let jdk = root.path().join("jdk");
    fake_java(&jdk, "17.0.9");
    let managed = root.path().join("managed");
    for jar in [
        "jadx-1.5.7/lib/jadx-1.5.7-all.jar",
        "apktool/apktool_3.0.3.jar",
        "smali/smali-3.0.10-fat-release.jar",
        "smali/baksmali-3.0.10-fat-release.jar",
    ] {
        let path = managed.join(jar);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"PK").unwrap();
    }
    let build_tools = root.path().join("sdk/build-tools/36.0.0");
    script(&build_tools.join("apksigner"), "echo 0.9");
    script(
        &build_tools.join("zipalign"),
        "echo 'Zip alignment utility'; echo 'Copyright'; exit 2",
    );
    script(
        &build_tools.join("aapt2"),
        "echo 'Android Asset Packaging Tool (aapt) 2.20-13193326'",
    );

    let env = Environment::from_pairs(
        [
            ("JAVA_HOME", jdk.as_os_str().to_owned()),
            ("ANDROID_HOME", root.path().join("sdk").into_os_string()),
        ],
        false,
    );
    let ctx = context(ToolchainSettings::default(), &managed, env);
    let mut progress = Vec::new();
    let report = detect_toolchain(
        &ctx,
        Duration::from_secs(20),
        &CancellationToken::new(),
        |i, _, id| progress.push((i, id)),
    )
    .await
    .unwrap();

    for tool in &report.tools {
        assert_eq!(
            tool.state,
            ToolState::Available,
            "{}: {:?} {:?}",
            tool.id,
            tool.message,
            tool.checked
        );
    }
    assert_eq!(report.available, ToolId::ALL.len());
    assert_eq!(progress.len(), ToolId::ALL.len());

    let jadx = report.get(ToolId::Jadx).unwrap();
    assert_eq!(jadx.version.as_deref(), Some("1.5.7"));
    assert_eq!(jadx.launcher, Some(Launcher::JavaJar));
    assert!(jadx
        .command
        .as_deref()
        .is_some_and(|command| command.contains("-cp") && command.contains("jadx.cli.JadxCLI")));
    assert_eq!(jadx.source, Some(ToolSource::Managed));

    let zipalign = report.get(ToolId::Zipalign).unwrap();
    assert_eq!(zipalign.version.as_deref(), Some("36.0.0"));
    assert_eq!(zipalign.build_tools_version.as_deref(), Some("36.0.0"));
    assert_eq!(
        report.get(ToolId::Java).unwrap().source,
        Some(ToolSource::JavaHome)
    );
}

#[tokio::test]
async fn reports_missing_tools_with_guidance() {
    let root = tempfile::tempdir().unwrap();
    let ctx = context(
        ToolchainSettings::default(),
        root.path(),
        Environment::from_pairs([("PATH", "")], false),
    );
    let report = detect_toolchain(
        &ctx,
        Duration::from_secs(5),
        &CancellationToken::new(),
        |_, _, _| {},
    )
    .await
    .unwrap();
    assert_eq!(report.missing, ToolId::ALL.len());
    for tool in &report.tools {
        assert_eq!(tool.state, ToolState::Missing);
        assert!(!tool.guidance.is_empty());
        assert!(tool.path.is_none());
    }
}

#[tokio::test]
async fn jar_tools_are_broken_without_java() {
    let root = tempfile::tempdir().unwrap();
    let jar = root.path().join("apktool_3.0.3.jar");
    std::fs::write(&jar, b"PK").unwrap();
    let ctx = context(
        ToolchainSettings::default(),
        root.path(),
        Environment::default(),
    );
    let status = detect_tool(
        ToolId::Apktool,
        &ctx,
        None,
        Duration::from_secs(5),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(status.state, ToolState::Broken);
    assert!(status.message.unwrap().contains("Java"));
}

#[tokio::test]
async fn old_java_is_reported_as_outdated() {
    let root = tempfile::tempdir().unwrap();
    let jdk = root.path().join("jdk8");
    fake_java(&jdk, "1.8.0_392");
    let settings = ToolchainSettings {
        java_home: Some(jdk.display().to_string()),
        ..Default::default()
    };
    let ctx = context(settings, root.path(), Environment::default());
    let status = detect_tool(
        ToolId::Java,
        &ctx,
        None,
        Duration::from_secs(5),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(status.state, ToolState::Outdated);
    assert_eq!(status.source, Some(ToolSource::Configured));
    assert!(status.message.unwrap().contains("17.0.0"));
}

#[tokio::test]
async fn falls_back_past_a_broken_candidate() {
    let root = tempfile::tempdir().unwrap();
    let broken = root.path().join("broken/zipalign");
    script(&broken, "echo 'segmentation fault' 1>&2; exit 139");
    let good = root.path().join("sdk/build-tools/35.0.0/zipalign");
    script(&good, "echo 'Zip alignment utility'; exit 2");
    let mut settings = ToolchainSettings::default();
    settings
        .tool_paths
        .insert("zipalign".into(), broken.display().to_string());
    settings.android_sdk_root = Some(root.path().join("sdk").display().to_string());
    let ctx = context(settings, &root.path().join("none"), Environment::default());
    let status = detect_tool(
        ToolId::Zipalign,
        &ctx,
        None,
        Duration::from_secs(5),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(status.state, ToolState::Available);
    assert_eq!(status.source, Some(ToolSource::AndroidSdk));
    assert_eq!(status.checked.len(), 2);
    assert!(status.checked[0].outcome.contains("did not identify"));
}

#[tokio::test]
async fn a_hanging_tool_times_out_and_is_broken() {
    let root = tempfile::tempdir().unwrap();
    let hanging = root.path().join("bin/aapt2");
    script(&hanging, "sleep 30");
    let env = Environment::from_pairs([("PATH", root.path().join("bin").into_os_string())], false);
    let ctx = context(ToolchainSettings::default(), &root.path().join("none"), env);
    let status = detect_tool(
        ToolId::Aapt2,
        &ctx,
        None,
        Duration::from_millis(300),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(status.state, ToolState::Broken);
    assert!(status.message.unwrap().contains("timed out"));
}

#[tokio::test]
async fn detection_can_be_cancelled() {
    let root = tempfile::tempdir().unwrap();
    let jdk = root.path().join("jdk");
    script(&jdk.join("bin/java"), "sleep 30");
    let env = Environment::from_pairs([("JAVA_HOME", jdk.into_os_string())], false);
    let ctx = context(ToolchainSettings::default(), &root.path().join("none"), env);
    let token = CancellationToken::new();
    let trigger = token.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        trigger.cancel();
    });
    let result = detect_toolchain(&ctx, Duration::from_secs(60), &token, |_, _, _| {}).await;
    assert!(matches!(result, Err(dexforge_engine::CoreError::Cancelled)));
}
