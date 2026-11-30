mod decode;
pub mod edit;
pub mod files;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::apk::{self, ApkSummary, ManifestInfo};
use crate::core::error::{CoreError, CoreResult};
use crate::core::events::{AppEvent, EventBus};
use crate::core::jobs::{JobId, JobManager};
use crate::core::time::now_millis;
use crate::java;
use crate::smali::{self, SmaliValidation};
use crate::storage::{Database, RecentProject};
use crate::tools::{ToolId, ToolManager};

pub use decode::DecodeProgress;
pub use edit::{SearchMatch, SearchResults, MAX_SEARCH_MATCHES};
pub use files::{FileContent, FileKind, FileNode, GroupId, TreeGroup, MAX_VIEW_BYTES};

pub const DECODE_JOB_KIND: &str = "project.decode";
pub const DISASSEMBLE_JOB_KIND: &str = "project.disassemble";
pub const JAVA_JOB_KIND: &str = "project.java";
const PROJECT_FILE: &str = "project.json";
const DECODED_DIR: &str = "decoded";
const JAVA_DIR: &str = "java";
const RECENT_LIMIT: usize = 20;
const WRITERS: [&str; 2] = [DECODE_JOB_KIND, DISASSEMBLE_JOB_KIND];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInfo {
    pub decompiled_at: i64,
    pub errors: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub apk_file: String,
    pub source_path: String,
    pub imported_at: i64,
    pub apk: ApkSummary,
    pub manifest: Option<ManifestInfo>,
    pub manifest_error: Option<String>,
    pub decoded_at: Option<i64>,
    #[serde(default)]
    pub modified_files: Vec<String>,
    #[serde(default)]
    pub java: Option<JavaInfo>,
}

impl Project {
    pub fn dir(&self) -> PathBuf {
        PathBuf::from(&self.dir)
    }

    pub fn apk_path(&self) -> PathBuf {
        self.dir().join(&self.apk_file)
    }

    pub fn decoded_dir(&self) -> PathBuf {
        self.dir().join(DECODED_DIR)
    }

    pub fn java_dir(&self) -> PathBuf {
        self.dir().join(JAVA_DIR)
    }

    fn api_level(&self) -> Option<u32> {
        self.manifest
            .as_ref()
            .and_then(|manifest| manifest.min_sdk.as_deref())
            .and_then(|sdk| sdk.trim().parse().ok())
    }

    fn edits_under(&self, prefixes: &[String]) -> Vec<String> {
        self.modified_files
            .iter()
            .filter(|file| {
                prefixes
                    .iter()
                    .any(|prefix| file.starts_with(prefix.as_str()))
            })
            .cloned()
            .collect()
    }

    fn recent(&self) -> RecentProject {
        RecentProject {
            id: self.id.clone(),
            name: self.name.clone(),
            package_name: self.manifest.as_ref().and_then(|m| m.package_name.clone()),
            project_dir: self.dir.clone(),
            opened_at: now_millis(),
            available: true,
        }
    }
}

fn slug(name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .take(48)
        .collect();
    let slug = slug.trim_matches(|c| c == '-' || c == '.').to_string();
    if slug.is_empty() {
        "project".into()
    } else {
        slug
    }
}

fn validate_id(id: &str) -> CoreResult<()> {
    let valid = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !id.starts_with('.');
    if valid {
        Ok(())
    } else {
        Err(CoreError::InvalidInput(format!(
            "`{id}` is not a project id"
        )))
    }
}

fn write_project(project: &Project) -> CoreResult<()> {
    let json = serde_json::to_vec_pretty(project)?;
    edit::atomic_write(&project.dir().join(PROJECT_FILE), &json)
}

fn guard_edits(project: &Project, prefixes: &[String], overwrite_edits: bool) -> CoreResult<()> {
    let files = project.edits_under(prefixes);
    if files.is_empty() || overwrite_edits {
        Ok(())
    } else {
        Err(CoreError::EditsWouldBeLost { files })
    }
}

pub fn read_manifest(decoded_dir: &Path) -> Result<ManifestInfo, String> {
    let manifest_path = decoded_dir.join("AndroidManifest.xml");
    let xml = std::fs::read_to_string(&manifest_path)
        .map_err(|error| format!("could not read {}: {error}", manifest_path.display()))?;
    let mut info = apk::parse_manifest(&xml)?;
    if let Ok(yml) = std::fs::read_to_string(decoded_dir.join("apktool.yml")) {
        apk::merge_apktool_yml(&mut info, &yml);
    }
    Ok(info)
}

#[derive(Clone)]
pub struct ProjectManager {
    root: PathBuf,
    framework_dir: PathBuf,
    database: Database,
    bus: EventBus,
    jobs: JobManager,
    tools: ToolManager,
    running: Arc<Mutex<HashMap<(String, &'static str), JobId>>>,
    metadata: Arc<Mutex<()>>,
}

impl ProjectManager {
    pub fn new(
        data_dir: &Path,
        database: Database,
        bus: EventBus,
        jobs: JobManager,
        tools: ToolManager,
    ) -> Self {
        Self {
            root: data_dir.join("projects"),
            framework_dir: data_dir.join("apktool-framework"),
            database,
            bus,
            jobs,
            tools,
            running: Arc::new(Mutex::new(HashMap::new())),
            metadata: Arc::new(Mutex::new(())),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn import(&self, apk_path: &Path) -> CoreResult<Project> {
        if !apk_path.is_file() {
            return Err(CoreError::PathNotFound(apk_path.to_path_buf()));
        }
        let summary = apk::read_summary(apk_path)?;
        let file_name = apk_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "app.apk".into());
        let name = apk_path
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| file_name.clone());
        let id = format!(
            "{}-{}",
            slug(&name),
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        );
        let dir = self.root.join(&id);
        std::fs::create_dir_all(&dir)
            .map_err(|error| CoreError::io(format!("creating {}", dir.display()), error))?;

        let apk_file = format!("{}.apk", slug(&name));
        let project = Project {
            id,
            name,
            dir: dir.display().to_string(),
            apk_file,
            source_path: apk_path.display().to_string(),
            imported_at: now_millis(),
            apk: summary,
            manifest: None,
            manifest_error: None,
            decoded_at: None,
            modified_files: Vec::new(),
            java: None,
        };
        let stored = std::fs::copy(apk_path, project.apk_path())
            .map_err(|error| CoreError::io(format!("copying {}", apk_path.display()), error))
            .and_then(|_| write_project(&project))
            .and_then(|_| self.database.recent_upsert(&project.recent()));
        if let Err(error) = stored {
            if let Err(cleanup) = std::fs::remove_dir_all(&dir) {
                tracing::warn!(dir = %dir.display(), error = %cleanup, "could not remove a failed import");
            }
            return Err(error);
        }
        tracing::info!(
            project = %project.id,
            apk = %apk_path.display(),
            dex_files = project.apk.dex_files.len(),
            "imported APK"
        );
        Ok(project)
    }

    pub fn load(&self, id: &str) -> CoreResult<Project> {
        validate_id(id)?;
        let path = self.root.join(id).join(PROJECT_FILE);
        let raw = std::fs::read(&path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => CoreError::ProjectNotFound(id.to_string()),
            _ => CoreError::io(format!("reading {}", path.display()), error),
        })?;
        let mut project: Project = serde_json::from_slice(&raw)?;
        project.dir = self.root.join(id).display().to_string();
        Ok(project)
    }

    pub fn open(&self, id: &str) -> CoreResult<Project> {
        let project = self.load(id)?;
        self.database.recent_upsert(&project.recent())?;
        tracing::info!(project = %project.id, "opened project");
        Ok(project)
    }

    pub fn recent(&self) -> CoreResult<Vec<RecentProject>> {
        let mut list = self.database.recent_list(RECENT_LIMIT)?;
        for entry in &mut list {
            entry.available = validate_id(&entry.id).is_ok()
                && self.root.join(&entry.id).join(PROJECT_FILE).is_file();
        }
        Ok(list)
    }

    pub fn remove_recent(&self, id: &str) -> CoreResult<bool> {
        self.database.recent_remove(id)
    }

    pub fn tree(&self, id: &str) -> CoreResult<Vec<TreeGroup>> {
        let project = self.load(id)?;
        files::build_tree(
            &project.dir(),
            &project.apk_file,
            &project.decoded_dir(),
            &project.java_dir().join(java::SOURCES_DIR),
        )
    }

    pub fn read_file(&self, id: &str, relative_path: &str) -> CoreResult<FileContent> {
        let project = self.load(id)?;
        files::read_file(&project.dir(), relative_path)
    }

    fn update_project(&self, id: &str, change: impl FnOnce(&mut Project)) -> CoreResult<Project> {
        let _guard = self.metadata.lock().unwrap_or_else(|p| p.into_inner());
        let mut project = self.load(id)?;
        change(&mut project);
        write_project(&project)?;
        self.bus
            .publish(AppEvent::ProjectUpdated(Box::new(project.clone())));
        Ok(project)
    }

    fn active_job(
        running: &HashMap<(String, &'static str), JobId>,
        jobs: &JobManager,
        id: &str,
        kind: &'static str,
    ) -> Option<JobId> {
        running.get(&(id.to_string(), kind)).copied().filter(|job| {
            jobs.snapshot(*job)
                .map(|snapshot| !snapshot.state.is_terminal())
                .unwrap_or(false)
        })
    }

    pub fn running_job(&self, id: &str, kind: &'static str) -> Option<JobId> {
        let running = self.running.lock().unwrap_or_else(|p| p.into_inner());
        Self::active_job(&running, &self.jobs, id, kind)
    }

    fn busy_writer(&self, id: &str) -> Option<&'static str> {
        let running = self.running.lock().unwrap_or_else(|p| p.into_inner());
        WRITERS
            .into_iter()
            .find(|kind| Self::active_job(&running, &self.jobs, id, kind).is_some())
    }

    fn launch<F, Fut>(
        &self,
        id: &str,
        kind: &'static str,
        title: &str,
        task: F,
    ) -> CoreResult<JobId>
    where
        F: FnOnce(crate::core::jobs::JobContext) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = CoreResult<serde_json::Value>> + Send + 'static,
    {
        let mut running = self.running.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(job) = Self::active_job(&running, &self.jobs, id, kind) {
            return Ok(job);
        }
        if WRITERS.contains(&kind) {
            if let Some(other) = WRITERS.into_iter().find(|other| {
                *other != kind && Self::active_job(&running, &self.jobs, id, other).is_some()
            }) {
                return Err(CoreError::InvalidInput(format!(
                    "wait for the running {} job to finish first",
                    if other == DECODE_JOB_KIND {
                        "Apktool decode"
                    } else {
                        "baksmali"
                    }
                )));
            }
        }
        let job = self.jobs.spawn(kind, title, task);
        running.insert((id.to_string(), kind), job);
        Ok(job)
    }

    pub fn start_decode(&self, id: &str, overwrite_edits: bool) -> CoreResult<JobId> {
        let project = self.load(id)?;
        if let Some(job) = self.running_job(id, DECODE_JOB_KIND) {
            return Ok(job);
        }
        guard_edits(&project, &[format!("{DECODED_DIR}/")], overwrite_edits)?;
        let manager = self.clone();
        let title = format!("Decode {}", project.name);
        self.launch(id, DECODE_JOB_KIND, &title, move |ctx| async move {
            let apktool = manager.tools.resolve_detected(ToolId::Apktool).await?;
            decode::run_apktool_decode(
                &ctx,
                &apktool,
                &project.apk_path(),
                &project.decoded_dir(),
                &manager.framework_dir,
                project.apk.dex_files.len(),
            )
            .await?;
            let updated = manager.finish_decode(&project.id)?;
            Ok(serde_json::json!({ "project": updated.id }))
        })
    }

    fn finish_decode(&self, id: &str) -> CoreResult<Project> {
        let decoded_dir = self.load(id)?.decoded_dir();
        let manifest = read_manifest(&decoded_dir);
        let prefix = format!("{DECODED_DIR}/");
        let project = self.update_project(id, |project| {
            match manifest {
                Ok(manifest) => {
                    project.manifest = Some(manifest);
                    project.manifest_error = None;
                }
                Err(error) => {
                    tracing::error!(project = %project.id, error = %error, "decoded manifest could not be parsed");
                    project.manifest = None;
                    project.manifest_error = Some(error);
                }
            }
            project.decoded_at = Some(now_millis());
            project.modified_files.retain(|file| !file.starts_with(&prefix));
        })?;
        self.database.recent_upsert(&project.recent())?;
        Ok(project)
    }

    pub fn start_disassemble(
        &self,
        id: &str,
        dex: Option<&str>,
        overwrite_edits: bool,
    ) -> CoreResult<JobId> {
        let project = self.load(id)?;
        if let Some(job) = self.running_job(id, DISASSEMBLE_JOB_KIND) {
            return Ok(job);
        }
        if !project.decoded_dir().join("apktool.yml").is_file() {
            return Err(CoreError::InvalidInput(
                "decode the project with Apktool first; Smali is disassembled into the Apktool project that is later rebuilt".into(),
            ));
        }
        let dex_files: Vec<String> = project
            .apk
            .dex_files
            .iter()
            .map(|d| d.name.clone())
            .collect();
        let plan = smali::plan(&dex_files, dex)?;
        let prefixes: Vec<String> = plan
            .iter()
            .map(|step| format!("{DECODED_DIR}/{}/", step.dir))
            .collect();
        guard_edits(&project, &prefixes, overwrite_edits)?;
        let manager = self.clone();
        let title = match dex {
            Some(dex) => format!("Disassemble {dex} of {}", project.name),
            None => format!("Disassemble {}", project.name),
        };
        self.launch(id, DISASSEMBLE_JOB_KIND, &title, move |ctx| async move {
            let baksmali = manager.tools.resolve_detected(ToolId::Baksmali).await?;
            smali::disassemble(
                &ctx,
                &baksmali,
                &project.apk_path(),
                &plan,
                &project.decoded_dir(),
                &project.dir(),
            )
            .await?;
            manager.update_project(&project.id, |project| {
                project.modified_files.retain(|file| {
                    !prefixes
                        .iter()
                        .any(|prefix| file.starts_with(prefix.as_str()))
                });
            })?;
            let dirs: Vec<String> = plan.into_iter().map(|step| step.dir).collect();
            Ok(serde_json::json!({ "project": project.id, "folders": dirs }))
        })
    }

    pub fn start_java(&self, id: &str, force: bool) -> CoreResult<Option<JobId>> {
        let project = self.load(id)?;
        if let Some(job) = self.running_job(id, JAVA_JOB_KIND) {
            return Ok(Some(job));
        }
        let apk_sha256 = java::sha256_file(&project.apk_path())?;
        if !force {
            if let Some(stamp) = java::cached_stamp(&project.java_dir(), &apk_sha256) {
                tracing::info!(project = %project.id, "JADX output is current; using the cached Java sources");
                if project.java.is_none() {
                    self.update_project(id, |project| {
                        project.java = Some(JavaInfo {
                            decompiled_at: stamp.finished_at,
                            errors: stamp.errors,
                        });
                    })?;
                }
                return Ok(None);
            }
        }
        let manager = self.clone();
        let title = format!("Decompile {} to Java", project.name);
        self.launch(id, JAVA_JOB_KIND, &title, move |ctx| async move {
            let jadx = manager.tools.resolve_detected(ToolId::Jadx).await?;
            let stamp = java::decompile(
                &ctx,
                &jadx,
                &project.apk_path(),
                &project.java_dir(),
                &apk_sha256,
            )
            .await?;
            manager.update_project(&project.id, |project| {
                project.java = Some(JavaInfo {
                    decompiled_at: stamp.finished_at,
                    errors: stamp.errors,
                });
            })?;
            Ok(serde_json::json!({ "project": project.id, "errors": stamp.errors }))
        })
        .map(Some)
    }

    pub fn write_file(&self, id: &str, relative_path: &str, content: &str) -> CoreResult<Project> {
        let project = self.load(id)?;
        if let Some(kind) = self.busy_writer(id) {
            return Err(CoreError::InvalidInput(format!(
                "{} is rewriting the project files; save again when it finishes",
                if kind == DECODE_JOB_KIND {
                    "Apktool"
                } else {
                    "baksmali"
                }
            )));
        }
        edit::write_file(&project.dir(), relative_path, content)?;
        tracing::info!(project = %project.id, path = relative_path, "saved file");
        if project
            .modified_files
            .iter()
            .any(|file| file == relative_path)
        {
            return Ok(project);
        }
        self.update_project(id, |project| {
            project.modified_files.push(relative_path.to_string());
            project.modified_files.sort();
        })
    }

    pub fn search(&self, id: &str, query: &str, case_sensitive: bool) -> CoreResult<SearchResults> {
        let project = self.load(id)?;
        edit::search_smali(
            &project.dir(),
            &project.decoded_dir(),
            query,
            case_sensitive,
            MAX_SEARCH_MATCHES,
        )
    }

    pub async fn validate_smali(
        &self,
        id: &str,
        relative_path: &str,
    ) -> CoreResult<SmaliValidation> {
        let project = self.load(id)?;
        if !relative_path.ends_with(".smali") || !files::is_editable(relative_path) {
            return Err(CoreError::InvalidInput(format!(
                "`{relative_path}` is not a Smali file of the decoded project"
            )));
        }
        let file = files::resolve_inside(&project.dir(), relative_path)?;
        let assembler = self.tools.resolve_detected(ToolId::Smali).await?;
        smali::validate(
            &assembler,
            relative_path,
            &file,
            project.api_level(),
            &project.dir(),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_filesystem_safe() {
        assert_eq!(slug("My App (v2)"), "My-App--v2");
        assert_eq!(slug("..."), "project");
        assert_eq!(slug("com.example_1"), "com.example_1");
    }

    #[test]
    fn project_ids_cannot_escape_the_root() {
        assert!(validate_id("app-1a2b3c4d").is_ok());
        for bad in ["", "..", "../x", "a/b", "a\\b", ".hidden"] {
            assert!(validate_id(bad).is_err(), "{bad}");
        }
    }
}
