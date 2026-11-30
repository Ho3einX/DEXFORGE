mod decode;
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
use crate::storage::{Database, RecentProject};
use crate::tools::{ToolId, ToolManager};

pub use decode::DecodeProgress;
pub use files::{FileContent, FileKind, FileNode, GroupId, TreeGroup, MAX_VIEW_BYTES};

pub const DECODE_JOB_KIND: &str = "project.decode";
const PROJECT_FILE: &str = "project.json";
const DECODED_DIR: &str = "decoded";
const RECENT_LIMIT: usize = 20;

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
    let path = project.dir().join(PROJECT_FILE);
    let json = serde_json::to_vec_pretty(project)?;
    std::fs::write(&path, json)
        .map_err(|error| CoreError::io(format!("writing {}", path.display()), error))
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
    decoding: Arc<Mutex<HashMap<String, JobId>>>,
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
            decoding: Arc::new(Mutex::new(HashMap::new())),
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
        files::build_tree(&project.dir(), &project.apk_file, &project.decoded_dir())
    }

    pub fn read_file(&self, id: &str, relative_path: &str) -> CoreResult<FileContent> {
        let project = self.load(id)?;
        files::read_file(&project.dir(), relative_path)
    }

    pub fn start_decode(&self, id: &str) -> CoreResult<JobId> {
        let project = self.load(id)?;
        let mut decoding = self.decoding.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(job) = decoding.get(id) {
            if self
                .jobs
                .snapshot(*job)
                .map(|snapshot| !snapshot.state.is_terminal())
                .unwrap_or(false)
            {
                return Ok(*job);
            }
        }
        let manager = self.clone();
        let title = format!("Decode {}", project.name);
        let job = self
            .jobs
            .spawn(DECODE_JOB_KIND, &title, move |ctx| async move {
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
                let updated = manager.finish_decode(project)?;
                Ok(serde_json::json!({ "project": updated.id }))
            });
        decoding.insert(id.to_string(), job);
        Ok(job)
    }

    fn finish_decode(&self, mut project: Project) -> CoreResult<Project> {
        match read_manifest(&project.decoded_dir()) {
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
        write_project(&project)?;
        self.database.recent_upsert(&project.recent())?;
        self.bus
            .publish(AppEvent::ProjectUpdated(Box::new(project.clone())));
        Ok(project)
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
