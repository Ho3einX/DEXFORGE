use std::path::Path;
use std::time::Duration;

use crate::core::error::{CoreError, CoreResult};
use crate::core::jobs::JobContext;
use crate::core::process::{run_process_streaming, OutputStream};
use crate::tools::{ResolvedTool, ToolId};

const DECODE_TIMEOUT: Duration = Duration::from_secs(60 * 60);
const ERROR_TAIL_LINES: usize = 20;

pub struct DecodeProgress {
    dex_total: usize,
    dex_done: usize,
    fraction: f32,
}

impl DecodeProgress {
    pub fn new(dex_total: usize) -> Self {
        Self {
            dex_total: dex_total.max(1),
            dex_done: 0,
            fraction: 0.0,
        }
    }

    pub fn observe(&mut self, line: &str) -> Option<(f32, String)> {
        let message = line.trim().strip_prefix("I: ")?.trim().to_string();
        let estimate = if message.starts_with("Loading resource table") {
            0.1
        } else if message.starts_with("Baksmaling") {
            self.dex_done = (self.dex_done + 1).min(self.dex_total);
            0.1 + 0.6 * self.dex_done as f32 / self.dex_total as f32
        } else if message.starts_with("Decoding value resources") {
            0.75
        } else if message.starts_with("Decoding file resources") {
            0.8
        } else if message.starts_with("Decoding AndroidManifest") {
            0.88
        } else if message.starts_with("Copying") {
            0.95
        } else {
            self.fraction
        };
        self.fraction = self.fraction.max(estimate);
        Some((self.fraction, message))
    }
}

fn log_line(stream: OutputStream, line: &str) {
    let trimmed = line.trim_end();
    if trimmed.is_empty() {
        return;
    }
    if trimmed.starts_with("W:") {
        tracing::warn!(target: "apktool", "{trimmed}");
    } else if trimmed.starts_with("E:") || trimmed.starts_with("S:") {
        tracing::error!(target: "apktool", "{trimmed}");
    } else if stream == OutputStream::Stderr && !trimmed.starts_with("I:") {
        tracing::warn!(target: "apktool", "{trimmed}");
    } else {
        tracing::info!(target: "apktool", "{trimmed}");
    }
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(ERROR_TAIL_LINES)..].join("\n")
}

fn remove_dir(path: &Path) -> CoreResult<()> {
    if path.exists() {
        std::fs::remove_dir_all(path)
            .map_err(|error| CoreError::io(format!("removing {}", path.display()), error))?;
    }
    Ok(())
}

pub async fn run_apktool_decode(
    ctx: &JobContext,
    apktool: &ResolvedTool,
    apk: &Path,
    output_dir: &Path,
    framework_dir: &Path,
    dex_total: usize,
) -> CoreResult<()> {
    let partial = output_dir.with_extension("partial");
    remove_dir(&partial)?;
    std::fs::create_dir_all(framework_dir)
        .map_err(|error| CoreError::io(format!("creating {}", framework_dir.display()), error))?;
    let spec = apktool
        .command()?
        .arg("d")
        .arg("-f")
        .arg("-p")
        .arg(framework_dir.as_os_str())
        .arg("-o")
        .arg(partial.as_os_str())
        .arg(apk.as_os_str())
        .timeout(DECODE_TIMEOUT);
    tracing::info!(command = %spec.display(), "decoding APK with Apktool");
    ctx.progress(Some(0.02), "Starting Apktool");

    let mut progress = DecodeProgress::new(dex_total);
    let result = run_process_streaming(&spec, ctx.token(), |stream, line| {
        log_line(stream, line);
        if let Some((fraction, message)) = progress.observe(line) {
            ctx.progress(Some(fraction), message);
        }
    })
    .await;

    let output = match result {
        Ok(output) => output,
        Err(error) => {
            remove_dir(&partial)?;
            return Err(error);
        }
    };
    if !output.success() {
        remove_dir(&partial)?;
        return Err(CoreError::ToolFailed {
            tool: ToolId::Apktool.to_string(),
            code: output.exit_code,
            stderr: tail(&output.combined()),
        });
    }
    if !partial.join("AndroidManifest.xml").is_file() {
        remove_dir(&partial)?;
        return Err(CoreError::ToolFailed {
            tool: ToolId::Apktool.to_string(),
            code: output.exit_code,
            stderr: "Apktool finished without writing AndroidManifest.xml".into(),
        });
    }
    remove_dir(output_dir)?;
    std::fs::rename(&partial, output_dir).map_err(|error| {
        CoreError::io(format!("moving {} into place", partial.display()), error)
    })?;
    ctx.progress(Some(1.0), "Decoded");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_follows_apktool_phases_monotonically() {
        let mut progress = DecodeProgress::new(2);
        assert_eq!(progress.observe("W: something odd"), None);
        assert_eq!(
            progress.observe("I: Loading resource table..."),
            Some((0.1, "Loading resource table...".into()))
        );
        let first = progress.observe("I: Baksmaling classes.dex...").unwrap().0;
        let second = progress.observe("I: Baksmaling classes2.dex...").unwrap().0;
        assert!(first < second && (second - 0.7).abs() < 1e-6);
        assert_eq!(
            progress.observe("I: Loading resource table...").unwrap().0,
            second
        );
        assert_eq!(
            progress.observe("I: Copying unknown files...").unwrap().0,
            0.95
        );
    }

    #[test]
    fn error_tail_keeps_the_last_lines() {
        let text = (1..=30)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let tail = tail(&text);
        assert!(tail.starts_with("11\n"));
        assert!(tail.ends_with("30"));
    }
}
