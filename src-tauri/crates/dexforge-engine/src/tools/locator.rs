use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::core::version::Version;
use crate::storage::settings::ToolchainSettings;
use crate::tools::catalog::ToolId;

const MAX_SCAN_DEPTH: usize = 4;
const MAX_SCAN_ENTRIES: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolSource {
    Configured,
    JavaHome,
    Managed,
    AndroidSdk,
    SystemPath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Launcher {
    Executable,
    JavaJar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    pub launcher: Launcher,
    pub source: ToolSource,
    pub build_tools_version: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Environment {
    vars: HashMap<String, OsString>,
    windows: bool,
}

impl Environment {
    pub fn from_process() -> Self {
        Self {
            vars: std::env::vars_os()
                .filter_map(|(key, value)| {
                    key.into_string()
                        .ok()
                        .map(|key| (key.to_ascii_uppercase(), value))
                })
                .collect(),
            windows: cfg!(windows),
        }
    }

    pub fn from_pairs<I, K, V>(pairs: I, windows: bool) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<OsString>,
    {
        Self {
            vars: pairs
                .into_iter()
                .map(|(key, value)| (key.into().to_ascii_uppercase(), value.into()))
                .collect(),
            windows,
        }
    }

    pub fn get(&self, key: &str) -> Option<&OsString> {
        self.vars
            .get(&key.to_ascii_uppercase())
            .filter(|value| !value.is_empty())
    }

    pub fn is_windows(&self) -> bool {
        self.windows
    }
}

#[derive(Debug, Clone)]
pub struct SearchContext {
    pub configured: BTreeMap<ToolId, PathBuf>,
    pub java_homes: Vec<(PathBuf, ToolSource)>,
    pub managed_dirs: Vec<PathBuf>,
    pub sdk_roots: Vec<PathBuf>,
    pub path_dirs: Vec<PathBuf>,
    pub windows: bool,
}

fn push_unique(target: &mut Vec<PathBuf>, path: PathBuf) {
    if !target.iter().any(|existing| existing == &path) {
        target.push(path);
    }
}

impl SearchContext {
    pub fn build(
        settings: &ToolchainSettings,
        default_managed_dir: &Path,
        env: &Environment,
    ) -> Self {
        let configured = settings
            .tool_paths
            .iter()
            .filter_map(|(key, value)| {
                ToolId::parse(key).map(|id| (id, PathBuf::from(value.trim())))
            })
            .collect();

        let mut java_homes = Vec::new();
        if let Some(home) = &settings.java_home {
            java_homes.push((PathBuf::from(home), ToolSource::Configured));
        }
        if let Some(home) = env.get("JAVA_HOME") {
            java_homes.push((PathBuf::from(home), ToolSource::JavaHome));
        }

        let mut managed_dirs = Vec::new();
        if let Some(dir) = &settings.managed_tools_dir {
            push_unique(&mut managed_dirs, PathBuf::from(dir));
        }
        if let Some(dir) = env.get("DEXFORGE_TOOLS_DIR") {
            push_unique(&mut managed_dirs, PathBuf::from(dir));
        }
        push_unique(&mut managed_dirs, default_managed_dir.to_path_buf());

        let mut sdk_roots = Vec::new();
        if let Some(root) = &settings.android_sdk_root {
            push_unique(&mut sdk_roots, PathBuf::from(root));
        }
        for key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
            if let Some(root) = env.get(key) {
                push_unique(&mut sdk_roots, PathBuf::from(root));
            }
        }
        if let Some(root) = android_studio_default_sdk(env) {
            push_unique(&mut sdk_roots, root);
        }

        let path_dirs = env
            .get("PATH")
            .map(|value| {
                if env.is_windows() {
                    value
                        .to_string_lossy()
                        .split(';')
                        .filter(|part| !part.is_empty())
                        .map(PathBuf::from)
                        .collect()
                } else {
                    std::env::split_paths(value).collect()
                }
            })
            .unwrap_or_default();

        Self {
            configured,
            java_homes,
            managed_dirs,
            sdk_roots,
            path_dirs,
            windows: env.is_windows(),
        }
    }

    pub fn executable_names(&self, base: &str) -> Vec<String> {
        if self.windows {
            vec![
                format!("{base}.exe"),
                format!("{base}.bat"),
                format!("{base}.cmd"),
            ]
        } else {
            vec![base.to_string()]
        }
    }

    pub fn candidates(&self, id: ToolId) -> Vec<Candidate> {
        let spec = id.spec();
        let mut found: Vec<Candidate> = Vec::new();
        let mut add = |candidate: Candidate| {
            if !found.iter().any(|existing| existing.path == candidate.path) {
                found.push(candidate);
            }
        };

        if let Some(path) = self.configured.get(&id) {
            if path.is_dir() {
                for candidate in self.scan_dir(id, path, ToolSource::Configured) {
                    add(candidate);
                }
                if id == ToolId::Java {
                    for candidate in
                        self.in_dir(id, &path.join("bin"), ToolSource::Configured, None)
                    {
                        add(candidate);
                    }
                }
            } else {
                let launcher = if is_jar(path) {
                    Launcher::JavaJar
                } else {
                    Launcher::Executable
                };
                add(Candidate {
                    path: path.clone(),
                    launcher,
                    source: ToolSource::Configured,
                    build_tools_version: None,
                });
            }
        }

        if id == ToolId::Java {
            for (home, source) in &self.java_homes {
                for candidate in self.in_dir(id, &home.join("bin"), *source, None) {
                    add(candidate);
                }
            }
        }

        for dir in &self.managed_dirs {
            for candidate in self.scan_dir(id, dir, ToolSource::Managed) {
                add(candidate);
            }
        }

        if spec.in_build_tools {
            for root in &self.sdk_roots {
                for (version, dir) in build_tools_dirs(root) {
                    for candidate in
                        self.in_dir(id, &dir, ToolSource::AndroidSdk, Some(version.clone()))
                    {
                        add(candidate);
                    }
                }
            }
        }

        for dir in &self.path_dirs {
            for candidate in self.in_dir(id, dir, ToolSource::SystemPath, None) {
                add(candidate);
            }
        }
        found
    }

    fn in_dir(
        &self,
        id: ToolId,
        dir: &Path,
        source: ToolSource,
        build_tools_version: Option<String>,
    ) -> Vec<Candidate> {
        let mut result = Vec::new();
        for base in id.spec().executables {
            for name in self.executable_names(base) {
                let path = dir.join(&name);
                if is_runnable(&path, self.windows) {
                    result.push(Candidate {
                        path,
                        launcher: Launcher::Executable,
                        source,
                        build_tools_version: build_tools_version.clone(),
                    });
                }
            }
        }
        result
    }

    fn scan_dir(&self, id: ToolId, root: &Path, source: ToolSource) -> Vec<Candidate> {
        if !root.is_dir() {
            return Vec::new();
        }
        let spec = id.spec();
        let jar_pattern = spec
            .jar_pattern
            .map(|pattern| Regex::new(pattern).expect("valid jar pattern"));
        let executable_names: Vec<String> = spec
            .executables
            .iter()
            .flat_map(|base| self.executable_names(base))
            .collect();

        let mut jars: Vec<(Option<Version>, PathBuf)> = Vec::new();
        let mut executables: Vec<PathBuf> = Vec::new();
        let mut stack = vec![(root.to_path_buf(), 0usize)];
        let mut visited = 0usize;
        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut children: Vec<PathBuf> = entries
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .collect();
            children.sort();
            for path in children {
                visited += 1;
                if visited > MAX_SCAN_ENTRIES {
                    tracing::warn!(root = %root.display(), "tool scan stopped after {MAX_SCAN_ENTRIES} entries");
                    break;
                }
                let Some(name) = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(str::to_string)
                else {
                    continue;
                };
                if path.is_dir() {
                    if depth + 1 < MAX_SCAN_DEPTH && !name.starts_with('.') {
                        stack.push((path, depth + 1));
                    }
                    continue;
                }
                if let Some(pattern) = &jar_pattern {
                    if pattern.is_match(&name) {
                        jars.push((version_in_name(&name), path));
                        continue;
                    }
                }
                if executable_names.iter().any(|candidate| candidate == &name)
                    && is_runnable(&path, self.windows)
                {
                    executables.push(path);
                }
            }
        }
        jars.sort_by(|a, b| b.0.cmp(&a.0));
        jars.into_iter()
            .map(|(_, path)| Candidate {
                path,
                launcher: Launcher::JavaJar,
                source,
                build_tools_version: None,
            })
            .chain(executables.into_iter().map(|path| Candidate {
                path,
                launcher: Launcher::Executable,
                source,
                build_tools_version: None,
            }))
            .collect()
    }
}

fn android_studio_default_sdk(env: &Environment) -> Option<PathBuf> {
    let path = if env.is_windows() {
        PathBuf::from(env.get("LOCALAPPDATA")?)
            .join("Android")
            .join("Sdk")
    } else if cfg!(target_os = "macos") {
        PathBuf::from(env.get("HOME")?)
            .join("Library")
            .join("Android")
            .join("sdk")
    } else {
        PathBuf::from(env.get("HOME")?).join("Android").join("Sdk")
    };
    path.is_dir().then_some(path)
}

pub fn build_tools_dirs(sdk_root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(sdk_root.join("build-tools")) else {
        return Vec::new();
    };
    let mut dirs: Vec<(Option<Version>, String, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_string();
            Some((Version::parse(&name), name, entry.path()))
        })
        .collect();
    dirs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    dirs.into_iter()
        .map(|(_, name, path)| (name, path))
        .collect()
}

fn version_in_name(name: &str) -> Option<Version> {
    let start = name.find(|c: char| c.is_ascii_digit())?;
    Version::parse(&name[start..])
}

fn is_jar(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
}

fn is_runnable(path: &Path, windows: bool) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    if windows {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn touch(path: &Path, executable: bool) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "#!/bin/sh\n").unwrap();
        let mode = if executable { 0o755 } else { 0o644 };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn context(settings: ToolchainSettings, managed: &Path, env: Environment) -> SearchContext {
        SearchContext::build(&settings, managed, &env)
    }

    #[test]
    fn prefers_newest_build_tools() {
        let sdk = tempfile::tempdir().unwrap();
        touch(&sdk.path().join("build-tools/34.0.0/zipalign"), true);
        touch(&sdk.path().join("build-tools/36.0.0/zipalign"), true);
        touch(&sdk.path().join("build-tools/9.0.0/zipalign"), true);
        let env =
            Environment::from_pairs([("ANDROID_HOME", sdk.path().as_os_str().to_owned())], false);
        let ctx = context(ToolchainSettings::default(), Path::new("/nonexistent"), env);
        let found = ctx.candidates(ToolId::Zipalign);
        let versions: Vec<_> = found
            .iter()
            .map(|c| c.build_tools_version.clone().unwrap())
            .collect();
        assert_eq!(versions, vec!["36.0.0", "34.0.0", "9.0.0"]);
        assert!(found.iter().all(|c| c.source == ToolSource::AndroidSdk));
    }

    #[test]
    fn finds_managed_jars_newest_first_and_ignores_non_executables() {
        let managed = tempfile::tempdir().unwrap();
        touch(&managed.path().join("smali/smali-2.5.2.jar"), false);
        touch(
            &managed.path().join("smali/smali-3.0.10-fat-release.jar"),
            false,
        );
        touch(
            &managed.path().join("smali/baksmali-3.0.10-fat-release.jar"),
            false,
        );
        touch(&managed.path().join("jadx-1.5.7/bin/jadx"), true);
        touch(
            &managed.path().join("jadx-1.5.7/lib/jadx-1.5.7-all.jar"),
            false,
        );
        touch(&managed.path().join("other/apktool"), false);
        let ctx = context(
            ToolchainSettings::default(),
            managed.path(),
            Environment::default(),
        );

        let smali = ctx.candidates(ToolId::Smali);
        assert_eq!(smali.len(), 2);
        assert!(smali[0].path.ends_with("smali-3.0.10-fat-release.jar"));
        assert_eq!(smali[0].launcher, Launcher::JavaJar);

        let jadx = ctx.candidates(ToolId::Jadx);
        assert_eq!(jadx[0].launcher, Launcher::JavaJar);
        assert_eq!(jadx[1].launcher, Launcher::Executable);

        assert!(ctx.candidates(ToolId::Apktool).is_empty());
    }

    #[test]
    fn configured_paths_take_priority_over_path_lookup() {
        let bin = tempfile::tempdir().unwrap();
        let custom = tempfile::tempdir().unwrap();
        touch(&bin.path().join("apktool"), true);
        let jar = custom.path().join("apktool_3.0.3.jar");
        touch(&jar, false);
        let mut settings = ToolchainSettings::default();
        settings
            .tool_paths
            .insert("apktool".into(), jar.display().to_string());
        let env = Environment::from_pairs([("PATH", bin.path().as_os_str().to_owned())], false);
        let found = context(settings, Path::new("/nonexistent"), env).candidates(ToolId::Apktool);
        assert_eq!(found[0].source, ToolSource::Configured);
        assert_eq!(found[0].launcher, Launcher::JavaJar);
        assert_eq!(found[1].source, ToolSource::SystemPath);
    }

    #[test]
    fn java_is_found_via_settings_then_java_home() {
        let configured = tempfile::tempdir().unwrap();
        let env_home = tempfile::tempdir().unwrap();
        touch(&configured.path().join("bin/java"), true);
        touch(&env_home.path().join("bin/java"), true);
        let settings = ToolchainSettings {
            java_home: Some(configured.path().display().to_string()),
            ..Default::default()
        };
        let env = Environment::from_pairs(
            [("JAVA_HOME", env_home.path().as_os_str().to_owned())],
            false,
        );
        let found = context(settings, Path::new("/nonexistent"), env).candidates(ToolId::Java);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].source, ToolSource::Configured);
        assert_eq!(found[1].source, ToolSource::JavaHome);
    }

    #[test]
    fn windows_lookup_uses_executable_extensions() {
        let bin = tempfile::tempdir().unwrap();
        touch(&bin.path().join("jadx.bat"), false);
        touch(&bin.path().join("jadx"), true);
        let env = Environment::from_pairs([("PATH", bin.path().as_os_str().to_owned())], true);
        let found = context(ToolchainSettings::default(), Path::new("/nonexistent"), env)
            .candidates(ToolId::Jadx);
        assert_eq!(found.len(), 1);
        assert!(found[0].path.ends_with("jadx.bat"));
    }
}
