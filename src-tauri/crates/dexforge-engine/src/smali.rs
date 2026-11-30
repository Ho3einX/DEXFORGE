use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::core::error::{CoreError, CoreResult};
use crate::core::fs::{remove_dir_if_exists, tail_lines};
use crate::core::jobs::JobContext;
use crate::core::process::{run_process, run_process_streaming, OutputStream};
use crate::tools::{ResolvedTool, ToolId};

const DISASSEMBLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const VALIDATE_TIMEOUT: Duration = Duration::from_secs(120);
const ERROR_TAIL_LINES: usize = 20;

pub fn smali_dir_for(dex_name: &str) -> Option<String> {
    let index = dex_name.strip_prefix("classes")?.strip_suffix(".dex")?;
    if index.is_empty() {
        return Some("smali".into());
    }
    let number: u32 = index.parse().ok()?;
    (number >= 2 && index == number.to_string()).then(|| format!("smali_classes{number}"))
}

fn rename(from: &Path, to: &Path) -> CoreResult<()> {
    std::fs::rename(from, to).map_err(|error| {
        CoreError::io(
            format!("moving {} to {}", from.display(), to.display()),
            error,
        )
    })
}

fn log_tool_line(tool: ToolId, stream: OutputStream, line: &str) {
    let trimmed = line.trim_end();
    if trimmed.is_empty() {
        return;
    }
    if stream == OutputStream::Stderr {
        tracing::warn!(target: "smali", tool = %tool, "{trimmed}");
    } else {
        tracing::info!(target: "smali", tool = %tool, "{trimmed}");
    }
}

#[derive(Debug, Clone)]
pub struct DisassemblePlan {
    pub dex: String,
    pub dir: String,
}

pub fn plan(dex_files: &[String], only: Option<&str>) -> CoreResult<Vec<DisassemblePlan>> {
    let selected: Vec<&String> = match only {
        Some(name) => {
            let found = dex_files.iter().find(|dex| dex.as_str() == name);
            vec![found.ok_or_else(|| {
                CoreError::InvalidInput(format!("`{name}` is not a DEX file of this APK"))
            })?]
        }
        None => dex_files.iter().collect(),
    };
    if selected.is_empty() {
        return Err(CoreError::InvalidInput(
            "this APK has no classes.dex files to disassemble".into(),
        ));
    }
    selected
        .into_iter()
        .map(|dex| {
            smali_dir_for(dex)
                .map(|dir| DisassemblePlan {
                    dex: dex.clone(),
                    dir,
                })
                .ok_or_else(|| {
                    CoreError::InvalidInput(format!("`{dex}` is not a classesN.dex file"))
                })
        })
        .collect()
}

fn swap_into_place(
    staging: &Path,
    backup: &Path,
    decoded_dir: &Path,
    dirs: &[String],
) -> CoreResult<()> {
    remove_dir_if_exists(backup)?;
    std::fs::create_dir_all(backup)
        .map_err(|error| CoreError::io(format!("creating {}", backup.display()), error))?;
    let mut moved: Vec<&String> = Vec::new();
    for dir in dirs {
        let target = decoded_dir.join(dir);
        let saved = backup.join(dir);
        let result = (|| {
            if target.exists() {
                rename(&target, &saved)?;
            }
            rename(&staging.join(dir), &target)
        })();
        if let Err(error) = result {
            for restored in moved.iter().copied().chain(std::iter::once(dir)) {
                let target = decoded_dir.join(restored);
                let saved = backup.join(restored);
                if saved.exists() {
                    if target.exists() {
                        if let Err(cleanup) = std::fs::remove_dir_all(&target) {
                            tracing::error!(path = %target.display(), error = %cleanup, "could not remove a partly swapped Smali folder");
                        }
                    }
                    if let Err(restore) = std::fs::rename(&saved, &target) {
                        tracing::error!(path = %target.display(), error = %restore, "could not restore the previous Smali folder");
                    }
                }
            }
            return Err(error);
        }
        moved.push(dir);
    }
    remove_dir_if_exists(backup)
}

pub async fn disassemble(
    ctx: &JobContext,
    baksmali: &ResolvedTool,
    apk: &Path,
    plan: &[DisassemblePlan],
    decoded_dir: &Path,
    work_dir: &Path,
) -> CoreResult<()> {
    let staging = work_dir.join("smali.partial");
    let backup = work_dir.join("smali.previous");
    remove_dir_if_exists(&staging)?;
    let total = plan.len() as f32;
    for (index, step) in plan.iter().enumerate() {
        ctx.check_cancelled()?;
        ctx.progress(
            Some(index as f32 / total),
            format!("Disassembling {}", step.dex),
        );
        let output_dir = staging.join(&step.dir);
        let input: PathBuf = PathBuf::from(format!("{}/{}", apk.display(), step.dex));
        let spec = baksmali
            .command()?
            .arg("d")
            .arg("-o")
            .arg(output_dir.as_os_str())
            .arg(input.as_os_str())
            .timeout(DISASSEMBLE_TIMEOUT);
        tracing::info!(command = %spec.display(), "disassembling {} with baksmali", step.dex);
        let result = run_process_streaming(&spec, ctx.token(), |stream, line| {
            log_tool_line(ToolId::Baksmali, stream, line)
        })
        .await;
        let failure = match result {
            Ok(output) if output.success() && output_dir.is_dir() => None,
            Ok(output) => Some(CoreError::ToolFailed {
                tool: ToolId::Baksmali.to_string(),
                code: output.exit_code,
                stderr: tail_lines(&output.combined(), ERROR_TAIL_LINES),
            }),
            Err(error) => Some(error),
        };
        if let Some(error) = failure {
            remove_dir_if_exists(&staging)?;
            return Err(error);
        }
    }
    ctx.check_cancelled().inspect_err(|_| {
        if let Err(cleanup) = std::fs::remove_dir_all(&staging) {
            tracing::warn!(error = %cleanup, "could not remove the Smali staging folder");
        }
    })?;
    let dirs: Vec<String> = plan.iter().map(|step| step.dir.clone()).collect();
    let swapped = swap_into_place(&staging, &backup, decoded_dir, &dirs);
    remove_dir_if_exists(&staging)?;
    swapped?;
    ctx.progress(Some(1.0), "Disassembled");
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmaliValidation {
    pub path: String,
    pub valid: bool,
    pub diagnostics: Vec<Diagnostic>,
}

fn diagnostic_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"^.*\[(\d+),(\d+)\]\s*(.+)$").expect("diagnostic pattern is valid")
    })
}

pub fn parse_diagnostics(output: &str) -> Vec<Diagnostic> {
    output
        .lines()
        .filter_map(|line| {
            let captures = diagnostic_pattern().captures(line.trim())?;
            Some(Diagnostic {
                line: captures[1].parse().ok(),
                column: captures[2].parse::<u32>().ok().map(|column| column + 1),
                message: captures[3].trim().to_string(),
            })
        })
        .collect()
}

pub fn validation_result(
    path: &str,
    output: &str,
    exit_code: Option<i32>,
    produced_dex: bool,
) -> SmaliValidation {
    let mut diagnostics = parse_diagnostics(output);
    let failed = !produced_dex || exit_code != Some(0);
    if failed && diagnostics.is_empty() {
        let detail = tail_lines(output, ERROR_TAIL_LINES);
        diagnostics.push(Diagnostic {
            line: None,
            column: None,
            message: if detail.is_empty() {
                format!("smali did not assemble the file (exit code {exit_code:?})")
            } else {
                detail
            },
        });
    }
    SmaliValidation {
        path: path.to_string(),
        valid: diagnostics.is_empty(),
        diagnostics,
    }
}

pub async fn validate(
    smali: &ResolvedTool,
    relative_path: &str,
    file: &Path,
    api_level: Option<u32>,
    work_dir: &Path,
) -> CoreResult<SmaliValidation> {
    let scratch = work_dir.join(format!("validate-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&scratch)
        .map_err(|error| CoreError::io(format!("creating {}", scratch.display()), error))?;
    let output_dex = scratch.join("check.dex");
    let mut spec = smali
        .command()?
        .arg("a")
        .arg("-o")
        .arg(output_dex.as_os_str());
    if let Some(api) = api_level {
        spec = spec.arg("-a").arg(api.to_string());
    }
    let spec = spec.arg(file.as_os_str()).timeout(VALIDATE_TIMEOUT);
    let result = run_process(&spec, None).await;
    let produced = output_dex.is_file();
    remove_dir_if_exists(&scratch)?;
    let output = result?;
    Ok(validation_result(
        relative_path,
        &output.combined(),
        output.exit_code,
        produced,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_dex_names_to_apktool_folders() {
        assert_eq!(smali_dir_for("classes.dex").as_deref(), Some("smali"));
        assert_eq!(
            smali_dir_for("classes2.dex").as_deref(),
            Some("smali_classes2")
        );
        assert_eq!(
            smali_dir_for("classes12.dex").as_deref(),
            Some("smali_classes12")
        );
        for bad in [
            "classes1.dex",
            "classes02.dex",
            "classesX.dex",
            "other.dex",
            "classes.jar",
        ] {
            assert_eq!(smali_dir_for(bad), None, "{bad}");
        }
    }

    #[test]
    fn plans_all_or_one_dex() {
        let dex = vec!["classes.dex".to_string(), "classes2.dex".to_string()];
        let all = plan(&dex, None).unwrap();
        assert_eq!(
            all.iter().map(|p| p.dir.as_str()).collect::<Vec<_>>(),
            ["smali", "smali_classes2"]
        );
        let one = plan(&dex, Some("classes2.dex")).unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].dir, "smali_classes2");
        assert_eq!(
            plan(&dex, Some("classes9.dex")).unwrap_err().code(),
            "invalid_input"
        );
        assert_eq!(plan(&[], None).unwrap_err().code(), "invalid_input");
    }

    #[test]
    fn parses_smali_assembler_diagnostics() {
        let output = "C:\\work\\p\\decoded\\smali\\A.smali[7,4] mismatched input 'bogus-op' expecting END_METHOD_DIRECTIVE\n/tmp/D.smali[6,4] Cannot get the location of a label that hasn't been placed yet.\nsome other line\n";
        assert_eq!(
            parse_diagnostics(output),
            [
                Diagnostic {
                    line: Some(7),
                    column: Some(5),
                    message: "mismatched input 'bogus-op' expecting END_METHOD_DIRECTIVE".into(),
                },
                Diagnostic {
                    line: Some(6),
                    column: Some(5),
                    message: "Cannot get the location of a label that hasn't been placed yet."
                        .into(),
                },
            ]
        );
    }

    #[test]
    fn validation_is_honest_about_unparsed_failures() {
        let ok = validation_result("a.smali", "", Some(0), true);
        assert!(ok.valid && ok.diagnostics.is_empty());

        let silent = validation_result("a.smali", "", Some(0), false);
        assert!(!silent.valid);
        assert_eq!(silent.diagnostics[0].line, None);

        let crashed = validation_result(
            "a.smali",
            "Exception in thread \"main\" java.lang.RuntimeException: boom",
            Some(1),
            false,
        );
        assert!(!crashed.valid);
        assert!(crashed.diagnostics[0].message.contains("boom"));

        let reported = validation_result("a.smali", "a.smali[3,0] bad", Some(0), false);
        assert_eq!(reported.diagnostics.len(), 1);
        assert_eq!(reported.diagnostics[0].line, Some(3));
    }

    #[test]
    fn swap_replaces_only_the_planned_folders() {
        let dir = tempfile::tempdir().unwrap();
        let decoded = dir.path().join("decoded");
        let staging = dir.path().join("staging");
        for (path, body) in [
            (decoded.join("smali/Old.smali"), "old"),
            (decoded.join("smali_classes2/Keep.smali"), "keep"),
            (staging.join("smali/New.smali"), "new"),
        ] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        swap_into_place(
            &staging,
            &dir.path().join("backup"),
            &decoded,
            &["smali".into()],
        )
        .unwrap();
        assert!(decoded.join("smali/New.smali").is_file());
        assert!(!decoded.join("smali/Old.smali").exists());
        assert!(decoded.join("smali_classes2/Keep.smali").is_file());
        assert!(!dir.path().join("backup").exists());
    }

    #[test]
    fn failed_swap_restores_the_previous_folder() {
        let dir = tempfile::tempdir().unwrap();
        let decoded = dir.path().join("decoded");
        std::fs::create_dir_all(decoded.join("smali")).unwrap();
        std::fs::write(decoded.join("smali/Edited.smali"), "edited").unwrap();
        let staging = dir.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        let error = swap_into_place(
            &staging,
            &dir.path().join("backup"),
            &decoded,
            &["smali".into()],
        )
        .unwrap_err();
        assert_eq!(error.code(), "io");
        assert_eq!(
            std::fs::read_to_string(decoded.join("smali/Edited.smali")).unwrap(),
            "edited"
        );
    }
}
