#![allow(dead_code)]

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use dexforge_engine::tools::Environment;
use dexforge_engine::AppCoreConfig;
use zip::write::SimpleFileOptions;

pub fn config(root: &Path, environment: Environment) -> AppCoreConfig {
    AppCoreConfig {
        data_dir: root.join("data"),
        log_dir: root.join("logs"),
        managed_tools_dir: root.join("data/tools"),
        environment,
        install_global_logger: false,
        echo_logs_to_stderr: false,
    }
}

pub fn empty_environment() -> Environment {
    Environment::from_pairs([("PATH", "")], cfg!(windows))
}

pub fn dex_header(class_defs: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x70];
    bytes[0..8].copy_from_slice(b"dex\n035\0");
    bytes[0x20..0x24].copy_from_slice(&0x70u32.to_le_bytes());
    bytes[0x24..0x28].copy_from_slice(&0x70u32.to_le_bytes());
    bytes[0x28..0x2c].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    bytes[0x60..0x64].copy_from_slice(&class_defs.to_le_bytes());
    bytes
}

pub fn synthetic_apk(path: &Path) {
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

pub struct FixtureTools {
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

pub fn fixture_tools() -> Result<FixtureTools, String> {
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

pub fn build_tiny_apk(tools: &FixtureTools, work: &Path) -> Result<PathBuf, String> {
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
