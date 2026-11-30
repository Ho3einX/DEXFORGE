use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::core::error::{CoreError, CoreResult};
use crate::core::fs::{remove_dir_if_exists, tail_lines};
use crate::core::jobs::JobContext;
use crate::core::process::{run_process_streaming, OutputStream};
use crate::core::time::now_millis;
use crate::tools::{ResolvedTool, ToolId};

pub const SOURCES_DIR: &str = "sources";
const STAMP_FILE: &str = "jadx.json";
const JADX_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);
const ERROR_TAIL_LINES: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JadxStamp {
    pub apk_sha256: String,
    pub errors: u32,
    pub finished_at: i64,
}

pub fn sha256_file(path: &Path) -> CoreResult<String> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| CoreError::io(format!("reading {}", path.display()), error))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| CoreError::io(format!("reading {}", path.display()), error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn read_stamp(java_dir: &Path) -> Option<JadxStamp> {
    let raw = std::fs::read(java_dir.join(STAMP_FILE)).ok()?;
    serde_json::from_slice(&raw).ok()
}

pub fn cached_stamp(java_dir: &Path, apk_sha256: &str) -> Option<JadxStamp> {
    read_stamp(java_dir)
        .filter(|stamp| stamp.apk_sha256 == apk_sha256 && java_dir.join(SOURCES_DIR).is_dir())
}

fn progress_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN
        .get_or_init(|| Regex::new(r"progress: (\d+) of (\d+)").expect("progress pattern is valid"))
}

fn errors_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"finished with errors, count: (\d+)").expect("errors pattern is valid")
    })
}

pub fn parse_progress(line: &str) -> Option<f32> {
    let captures = progress_pattern().captures_iter(line).last()?;
    let done: f32 = captures[1].parse().ok()?;
    let total: f32 = captures[2].parse().ok()?;
    (total > 0.0).then(|| (done / total).clamp(0.0, 1.0))
}

pub fn parse_error_count(output: &str) -> Option<u32> {
    errors_pattern()
        .captures_iter(output)
        .last()
        .and_then(|captures| captures[1].parse().ok())
}

fn log_line(stream: OutputStream, line: &str) {
    for part in line.split('\r') {
        let trimmed = part.trim();
        if trimmed.is_empty() || trimmed.contains("progress:") {
            continue;
        }
        if trimmed.starts_with("ERROR") {
            tracing::error!(target: "jadx", "{trimmed}");
        } else if trimmed.starts_with("WARN") || stream == OutputStream::Stderr {
            tracing::warn!(target: "jadx", "{trimmed}");
        } else {
            tracing::info!(target: "jadx", "{trimmed}");
        }
    }
}

fn has_files(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}

pub async fn decompile(
    ctx: &JobContext,
    jadx: &ResolvedTool,
    apk: &Path,
    java_dir: &Path,
    apk_sha256: &str,
) -> CoreResult<JadxStamp> {
    let partial = java_dir.with_extension("partial");
    remove_dir_if_exists(&partial)?;
    let spec = jadx
        .command()?
        .arg("--no-res")
        .arg("--log-level")
        .arg("progress")
        .arg("-d")
        .arg(partial.as_os_str())
        .arg(apk.as_os_str())
        .timeout(JADX_TIMEOUT);
    tracing::info!(command = %spec.display(), "decompiling APK with JADX");
    ctx.progress(Some(0.02), "Starting JADX");
    let result = run_process_streaming(&spec, ctx.token(), |stream, line| {
        log_line(stream, line);
        if let Some(fraction) = parse_progress(line) {
            ctx.progress(Some(0.05 + 0.9 * fraction), "Decompiling classes");
        }
    })
    .await;
    let output = match result {
        Ok(output) => output,
        Err(error) => {
            remove_dir_if_exists(&partial)?;
            return Err(error);
        }
    };
    let combined = output.combined();
    let errors = parse_error_count(&combined);
    let sources = partial.join(SOURCES_DIR);
    let produced = sources.is_dir() && has_files(&sources);
    let accepted = produced && (output.success() || errors.is_some());
    if !accepted {
        remove_dir_if_exists(&partial)?;
        return Err(CoreError::ToolFailed {
            tool: ToolId::Jadx.to_string(),
            code: output.exit_code,
            stderr: if produced || !output.success() {
                tail_lines(&combined, ERROR_TAIL_LINES)
            } else {
                "JADX finished without writing any Java sources".into()
            },
        });
    }
    let stamp = JadxStamp {
        apk_sha256: apk_sha256.to_string(),
        errors: errors.unwrap_or(0),
        finished_at: now_millis(),
    };
    if stamp.errors > 0 {
        tracing::warn!(
            target: "jadx",
            "JADX could not fully decompile {} method(s) or class(es); those parts show JADX's failure notes in the Java view",
            stamp.errors
        );
    }
    let json = serde_json::to_vec_pretty(&stamp)?;
    std::fs::write(partial.join(STAMP_FILE), json).map_err(|error| {
        CoreError::io(
            format!("writing {}", partial.join(STAMP_FILE).display()),
            error,
        )
    })?;
    remove_dir_if_exists(java_dir)?;
    std::fs::rename(&partial, java_dir).map_err(|error| {
        CoreError::io(format!("moving {} into place", partial.display()), error)
    })?;
    ctx.progress(Some(1.0), "Decompiled");
    Ok(stamp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_files_with_sha256() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.bin");
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_file(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parses_progress_and_error_counts() {
        assert_eq!(parse_progress("INFO  - progress: 0 of 4 (0%)"), Some(0.0));
        assert_eq!(
            parse_progress("INFO  - progress: 1 of 4 (25%)\rINFO  - progress: 3 of 4 (75%)"),
            Some(0.75)
        );
        assert_eq!(parse_progress("INFO  - loading ..."), None);
        assert_eq!(parse_progress("progress: 0 of 0"), None);
        assert_eq!(
            parse_error_count("INFO - x\nERROR - finished with errors, count: 12\n"),
            Some(12)
        );
        assert_eq!(parse_error_count("INFO  - done"), None);
    }

    #[test]
    fn cache_requires_matching_hash_and_sources() {
        let dir = tempfile::tempdir().unwrap();
        let java = dir.path().join("java");
        std::fs::create_dir_all(&java).unwrap();
        let stamp = JadxStamp {
            apk_sha256: "aa".into(),
            errors: 0,
            finished_at: 1,
        };
        std::fs::write(java.join(STAMP_FILE), serde_json::to_vec(&stamp).unwrap()).unwrap();
        assert_eq!(cached_stamp(&java, "aa"), None);
        std::fs::create_dir_all(java.join(SOURCES_DIR)).unwrap();
        assert_eq!(cached_stamp(&java, "aa"), Some(stamp));
        assert_eq!(cached_stamp(&java, "bb"), None);
    }
}
