mod catalog;
mod locator;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use regex::Regex;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::core::error::{CoreError, CoreResult};
use crate::core::events::{AppEvent, EventBus};
use crate::core::jobs::JobContext;
use crate::core::process::{run_process, CommandSpec};
use crate::core::time::now_millis;
use crate::core::version::Version;
use crate::storage::settings::{AppSettings, SettingsManager};
use crate::storage::Database;

pub use catalog::{ToolId, ToolSpec, VersionProbe, CATALOG};
pub use locator::{build_tools_dirs, Candidate, Environment, Launcher, SearchContext, ToolSource};

const REPORT_STATE_KEY: &str = "toolchain.lastReport";
const MAX_EXCERPT_CHARS: usize = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolState {
    Available,
    Outdated,
    Broken,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckedCandidate {
    pub path: String,
    pub source: ToolSource,
    pub launcher: Launcher,
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub id: ToolId,
    pub name: String,
    pub purpose: String,
    pub state: ToolState,
    pub version: Option<String>,
    pub min_version: Option<String>,
    pub path: Option<String>,
    pub launcher: Option<Launcher>,
    pub source: Option<ToolSource>,
    pub build_tools_version: Option<String>,
    pub command: Option<String>,
    pub output_excerpt: Option<String>,
    pub message: Option<String>,
    pub guidance: String,
    pub homepage: String,
    pub checked: Vec<CheckedCandidate>,
    pub alternatives: Vec<String>,
}

impl ToolStatus {
    fn base(id: ToolId) -> Self {
        let spec = id.spec();
        Self {
            id,
            name: spec.display_name.to_string(),
            purpose: spec.purpose.to_string(),
            state: ToolState::Missing,
            version: None,
            min_version: spec.min_version.as_ref().map(ToString::to_string),
            path: None,
            launcher: None,
            source: None,
            build_tools_version: None,
            command: None,
            output_excerpt: None,
            message: None,
            guidance: spec.guidance.to_string(),
            homepage: spec.homepage.to_string(),
            checked: Vec::new(),
            alternatives: Vec::new(),
        }
    }

    pub fn is_usable(&self) -> bool {
        matches!(self.state, ToolState::Available | ToolState::Outdated) && self.path.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainReport {
    pub checked_at: i64,
    pub tools: Vec<ToolStatus>,
    pub managed_dirs: Vec<String>,
    pub sdk_roots: Vec<String>,
    pub available: usize,
    pub missing: usize,
    pub problems: usize,
}

impl ToolchainReport {
    fn new(tools: Vec<ToolStatus>, context: &SearchContext) -> Self {
        let available = tools
            .iter()
            .filter(|t| t.state == ToolState::Available)
            .count();
        let missing = tools
            .iter()
            .filter(|t| t.state == ToolState::Missing)
            .count();
        Self {
            checked_at: now_millis(),
            problems: tools.len() - available - missing,
            available,
            missing,
            tools,
            managed_dirs: context
                .managed_dirs
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
            sdk_roots: context
                .sdk_roots
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
        }
    }

    pub fn get(&self, id: ToolId) -> Option<&ToolStatus> {
        self.tools.iter().find(|tool| tool.id == id)
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedTool {
    pub id: ToolId,
    pub path: PathBuf,
    pub launcher: Launcher,
    pub java: Option<PathBuf>,
}

impl ResolvedTool {
    pub fn command(&self) -> CoreResult<CommandSpec> {
        let mut spec = match self.launcher {
            Launcher::Executable => CommandSpec::new(&self.path),
            Launcher::JavaJar => {
                let java = self.java.clone().ok_or_else(|| CoreError::ToolNotFound {
                    tool: ToolId::Java.to_string(),
                })?;
                match self.id.spec().jar_main_class {
                    Some(main) => CommandSpec::new(java)
                        .arg("-cp")
                        .arg(self.path.as_os_str())
                        .arg(main),
                    None => CommandSpec::new(java)
                        .arg("-jar")
                        .arg(self.path.as_os_str()),
                }
            }
        };
        if let Some(java) = &self.java {
            for (key, value) in java_environment(java) {
                spec = spec.env(key, value);
            }
        }
        Ok(spec)
    }
}

fn java_home_of(java: &Path) -> Option<PathBuf> {
    let bin = java.parent()?;
    if bin.file_name()?.eq_ignore_ascii_case("bin") {
        bin.parent().map(Path::to_path_buf)
    } else {
        None
    }
}

fn java_environment(java: &Path) -> Vec<(OsString, OsString)> {
    let mut env = Vec::new();
    if let Some(home) = java_home_of(java) {
        env.push((OsString::from("JAVA_HOME"), home.into_os_string()));
    }
    if let Some(bin) = java.parent() {
        let mut paths = vec![bin.to_path_buf()];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            env.push((OsString::from("PATH"), joined));
        }
    }
    env
}

pub fn parse_version(id: ToolId, output: &str) -> Option<String> {
    let spec = id.spec();
    let pattern = Regex::new(spec.version_pattern).ok()?;
    let captures = pattern.captures(output)?;
    match spec.probe {
        VersionProbe::UsageBanner => Some(String::new()),
        VersionProbe::Args(_) => captures.get(1).map(|m| m.as_str().trim().to_string()),
    }
}

fn excerpt(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= MAX_EXCERPT_CHARS {
        trimmed.to_string()
    } else {
        let mut cut: String = trimmed.chars().take(MAX_EXCERPT_CHARS).collect();
        cut.push('…');
        cut
    }
}

enum ProbeResult {
    Ok {
        version: Option<String>,
        parsed: Option<Version>,
        command: String,
        output: String,
    },
    Failed {
        command: Option<String>,
        output: Option<String>,
        reason: String,
    },
}

async fn probe(
    id: ToolId,
    candidate: &Candidate,
    java: Option<&Path>,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Result<ProbeResult, CoreError> {
    let spec = id.spec();
    if candidate.launcher == Launcher::JavaJar && java.is_none() {
        return Ok(ProbeResult::Failed {
            command: None,
            output: None,
            reason: "requires a working Java runtime, which was not detected".into(),
        });
    }
    let resolved = ResolvedTool {
        id,
        path: candidate.path.clone(),
        launcher: candidate.launcher,
        java: if spec.requires_java {
            java.map(Path::to_path_buf)
        } else {
            None
        },
    };
    let mut command = resolved.command()?.timeout(timeout);
    if let VersionProbe::Args(args) = spec.probe {
        command = command.args(args.iter().copied());
    }
    let display = command.display();
    match run_process(&command, Some(cancel)).await {
        Ok(output) => {
            let combined = output.combined();
            match parse_version(id, &combined) {
                Some(raw) => {
                    let version = if raw.is_empty() {
                        candidate.build_tools_version.clone()
                    } else {
                        Some(raw)
                    };
                    let parsed = version.as_deref().and_then(Version::parse).map(|v| {
                        if id == ToolId::Java {
                            v.normalize_java()
                        } else {
                            v
                        }
                    });
                    Ok(ProbeResult::Ok {
                        version,
                        parsed,
                        command: display,
                        output: combined,
                    })
                }
                None => Ok(ProbeResult::Failed {
                    reason: format!(
                        "ran but its output did not identify {} (exit code {:?})",
                        spec.display_name, output.exit_code
                    ),
                    command: Some(display),
                    output: Some(combined),
                }),
            }
        }
        Err(CoreError::Cancelled) => Err(CoreError::Cancelled),
        Err(error) => Ok(ProbeResult::Failed {
            command: Some(display),
            output: None,
            reason: error.to_string(),
        }),
    }
}

pub async fn detect_tool(
    id: ToolId,
    context: &SearchContext,
    java: Option<&Path>,
    timeout: Duration,
    cancel: &CancellationToken,
) -> CoreResult<ToolStatus> {
    let spec = id.spec();
    let mut status = ToolStatus::base(id);
    let candidates = context.candidates(id);
    if candidates.is_empty() {
        status.message = Some(format!(
            "{} was not found in any configured location.",
            spec.display_name
        ));
        return Ok(status);
    }

    let mut fallback: Option<ToolStatus> = None;
    for (index, candidate) in candidates.iter().enumerate() {
        let result = probe(id, candidate, java, timeout, cancel).await?;
        let path = candidate.path.display().to_string();
        match result {
            ProbeResult::Ok {
                version,
                parsed,
                command,
                output,
            } => {
                let outdated = match (&spec.min_version, &parsed) {
                    (Some(min), Some(found)) => found < min,
                    _ => false,
                };
                let mut found = status.clone();
                found.state = if outdated {
                    ToolState::Outdated
                } else {
                    ToolState::Available
                };
                found.version = version.clone();
                found.path = Some(path.clone());
                found.launcher = Some(candidate.launcher);
                found.source = Some(candidate.source);
                found.build_tools_version = candidate.build_tools_version.clone();
                found.command = Some(command);
                found.output_excerpt = Some(excerpt(&output));
                found.message = if outdated {
                    Some(format!(
                        "Version {} is older than the supported minimum {}.",
                        version.unwrap_or_default(),
                        spec.min_version
                            .as_ref()
                            .map(ToString::to_string)
                            .unwrap_or_default()
                    ))
                } else {
                    None
                };
                status.checked.push(CheckedCandidate {
                    path,
                    source: candidate.source,
                    launcher: candidate.launcher,
                    outcome: if outdated {
                        "outdated".into()
                    } else {
                        "ok".into()
                    },
                });
                found.checked = status.checked.clone();
                if !outdated {
                    found.alternatives = candidates[index + 1..]
                        .iter()
                        .map(|c| c.path.display().to_string())
                        .collect();
                    return Ok(found);
                }
                if fallback.is_none() {
                    fallback = Some(found);
                }
            }
            ProbeResult::Failed {
                command,
                output,
                reason,
            } => {
                status.checked.push(CheckedCandidate {
                    path: path.clone(),
                    source: candidate.source,
                    launcher: candidate.launcher,
                    outcome: reason.clone(),
                });
                if status.path.is_none() {
                    status.path = Some(path);
                    status.launcher = Some(candidate.launcher);
                    status.source = Some(candidate.source);
                    status.build_tools_version = candidate.build_tools_version.clone();
                    status.command = command;
                    status.output_excerpt = output.map(|o| excerpt(&o));
                    status.message = Some(reason);
                }
            }
        }
    }

    if let Some(mut outdated) = fallback {
        outdated.checked = status.checked;
        return Ok(outdated);
    }
    status.state = ToolState::Broken;
    Ok(status)
}

pub async fn detect_toolchain(
    context: &SearchContext,
    timeout: Duration,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(usize, usize, ToolId),
) -> CoreResult<ToolchainReport> {
    let total = ToolId::ALL.len();
    on_progress(0, total, ToolId::Java);
    let java_status = detect_tool(ToolId::Java, context, None, timeout, cancel).await?;
    let java_path = java_status
        .is_usable()
        .then(|| java_status.path.clone().map(PathBuf::from))
        .flatten();
    let mut tools = vec![java_status];
    for (index, id) in ToolId::ALL.into_iter().enumerate().skip(1) {
        if cancel.is_cancelled() {
            return Err(CoreError::Cancelled);
        }
        on_progress(index, total, id);
        tools.push(detect_tool(id, context, java_path.as_deref(), timeout, cancel).await?);
    }
    Ok(ToolchainReport::new(tools, context))
}

#[derive(Clone)]
pub struct ToolManager {
    settings: SettingsManager,
    database: Database,
    bus: EventBus,
    environment: Arc<Environment>,
    default_managed_dir: PathBuf,
    last: Arc<RwLock<Option<ToolchainReport>>>,
}

impl ToolManager {
    pub fn new(
        settings: SettingsManager,
        database: Database,
        bus: EventBus,
        environment: Environment,
        default_managed_dir: PathBuf,
    ) -> Self {
        let cached = database
            .state_get(REPORT_STATE_KEY)
            .ok()
            .flatten()
            .and_then(|value| serde_json::from_value(value).ok());
        Self {
            settings,
            database,
            bus,
            environment: Arc::new(environment),
            default_managed_dir,
            last: Arc::new(RwLock::new(cached)),
        }
    }

    pub fn default_managed_dir(&self) -> &Path {
        &self.default_managed_dir
    }

    pub fn search_context(&self) -> SearchContext {
        SearchContext::build(
            &self.settings.get().toolchain,
            &self.default_managed_dir,
            &self.environment,
        )
    }

    pub fn last_report(&self) -> Option<ToolchainReport> {
        self.last.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub async fn detect(&self, job: Option<&JobContext>) -> CoreResult<ToolchainReport> {
        let context = self.search_context();
        let timeout = Duration::from_secs(self.settings.get().toolchain.process_timeout_secs);
        let owned_token = CancellationToken::new();
        let token = job.map(|ctx| ctx.token().clone()).unwrap_or(owned_token);
        tracing::info!(
            managed = ?context.managed_dirs,
            sdk_roots = ?context.sdk_roots,
            "detecting Android toolchain"
        );
        let report = detect_toolchain(&context, timeout, &token, |index, total, id| {
            if let Some(ctx) = job {
                ctx.progress(
                    Some(index as f32 / total as f32),
                    format!("Checking {}", id.spec().display_name),
                );
            }
        })
        .await?;
        for tool in &report.tools {
            match tool.state {
                ToolState::Available => tracing::info!(
                    tool = %tool.id,
                    version = tool.version.as_deref().unwrap_or("unknown"),
                    path = tool.path.as_deref().unwrap_or(""),
                    "tool available"
                ),
                ToolState::Missing => tracing::warn!(tool = %tool.id, "tool missing"),
                _ => tracing::warn!(
                    tool = %tool.id,
                    state = ?tool.state,
                    reason = tool.message.as_deref().unwrap_or(""),
                    "tool problem"
                ),
            }
        }
        if let Err(error) = self
            .database
            .state_set(REPORT_STATE_KEY, &serde_json::to_value(&report)?)
        {
            tracing::warn!(error = %error, "failed to cache toolchain report");
        }
        *self.last.write().unwrap_or_else(|p| p.into_inner()) = Some(report.clone());
        self.bus.publish(AppEvent::ToolchainUpdated(report.clone()));
        Ok(report)
    }

    pub fn set_tool_path(&self, id: ToolId, path: Option<&str>) -> CoreResult<AppSettings> {
        let value = match path.map(str::trim) {
            Some(path) if !path.is_empty() => {
                if !Path::new(path).exists() {
                    return Err(CoreError::PathNotFound(PathBuf::from(path)));
                }
                serde_json::Value::String(path.to_string())
            }
            _ => serde_json::Value::Null,
        };
        let mut paths = serde_json::Map::new();
        paths.insert(id.as_str().to_string(), value);
        self.settings
            .update(&serde_json::json!({ "toolchain": { "toolPaths": paths } }))
    }

    pub async fn resolve_detected(&self, id: ToolId) -> CoreResult<ResolvedTool> {
        if self.last_report().is_none() {
            self.detect(None).await?;
        }
        self.resolve(id)
    }

    pub fn resolve(&self, id: ToolId) -> CoreResult<ResolvedTool> {
        let report = self.last_report().ok_or_else(|| CoreError::ToolNotFound {
            tool: id.to_string(),
        })?;
        let status = report
            .get(id)
            .filter(|status| status.is_usable())
            .ok_or_else(|| CoreError::ToolNotFound {
                tool: id.to_string(),
            })?;
        let java = report
            .get(ToolId::Java)
            .filter(|java| java.is_usable())
            .and_then(|java| java.path.clone())
            .map(PathBuf::from);
        Ok(ResolvedTool {
            id,
            path: PathBuf::from(status.path.clone().unwrap_or_default()),
            launcher: status.launcher.unwrap_or(Launcher::Executable),
            java: if id.spec().requires_java || status.launcher == Some(Launcher::JavaJar) {
                java
            } else {
                None
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_tool_version_output() {
        let cases: &[(ToolId, &str, &str)] = &[
            (
                ToolId::Java,
                "openjdk version \"17.0.21.1\" 2026-11-17\nOpenJDK Runtime Environment",
                "17.0.21.1",
            ),
            (
                ToolId::Java,
                "java version \"1.8.0_392\"\nJava(TM) SE Runtime",
                "1.8.0_392",
            ),
            (
                ToolId::Jadx,
                "WARN  - Can't load locale from config, using default\n1.5.7",
                "1.5.7",
            ),
            (ToolId::Apktool, "3.0.3", "3.0.3"),
            (ToolId::Apktool, "v2.9.3", "2.9.3"),
            (
                ToolId::Smali,
                "smali 3.0.10 (http://smali.org)\nCopyright (C) 2010 Ben Gruver",
                "3.0.10",
            ),
            (
                ToolId::Baksmali,
                "baksmali 3.0.10 (http://smali.org)",
                "3.0.10",
            ),
            (ToolId::Apksigner, "0.9", "0.9"),
            (
                ToolId::Aapt2,
                "Android Asset Packaging Tool (aapt) 2.20-13193326",
                "2.20",
            ),
        ];
        for (id, output, expected) in cases {
            assert_eq!(
                parse_version(*id, output).as_deref(),
                Some(*expected),
                "{id}: {output}"
            );
        }
    }

    #[test]
    fn rejects_unrelated_output() {
        assert_eq!(
            parse_version(ToolId::Smali, "baksmali 3.0.10 (http://smali.org)"),
            None
        );
        assert_eq!(parse_version(ToolId::Java, "command not found"), None);
        assert_eq!(
            parse_version(ToolId::Apksigner, "Usage: something else"),
            None
        );
        assert_eq!(
            parse_version(ToolId::Zipalign, "Zip alignment utility\nCopyright").as_deref(),
            Some("")
        );
        assert_eq!(parse_version(ToolId::Zipalign, "unrelated"), None);
    }

    #[test]
    fn excerpt_is_bounded() {
        let long = "x".repeat(MAX_EXCERPT_CHARS * 2);
        assert_eq!(excerpt(&long).chars().count(), MAX_EXCERPT_CHARS + 1);
    }

    #[test]
    fn java_home_is_derived_from_bin_java() {
        assert_eq!(
            java_home_of(Path::new("/opt/jdk-17/bin/java")),
            Some(PathBuf::from("/opt/jdk-17"))
        );
        assert_eq!(java_home_of(Path::new("/usr/local/java")), None);
    }
}
