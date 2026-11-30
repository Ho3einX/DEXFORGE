use std::io::Read;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::error::{CoreError, CoreResult};

pub const MAX_VIEW_BYTES: u64 = 2 * 1024 * 1024;
const BINARY_SNIFF_BYTES: usize = 8000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileNode {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub children: Vec<FileNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GroupId {
    Manifest,
    Resources,
    Smali,
    JavaSources,
    Assets,
    NativeLibraries,
    Original,
    Other,
}

impl GroupId {
    fn label(self) -> &'static str {
        match self {
            Self::Manifest => "Manifest",
            Self::Resources => "Resources",
            Self::Smali => "Smali",
            Self::JavaSources => "Java Sources",
            Self::Assets => "Assets",
            Self::NativeLibraries => "Native Libraries",
            Self::Original => "Original",
            Self::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeGroup {
    pub id: GroupId,
    pub label: String,
    pub nodes: Vec<FileNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Text,
    Binary,
    TooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileContent {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub kind: FileKind,
    pub language: String,
    pub content: Option<String>,
    pub limit: u64,
    pub editable: bool,
}

const EDITABLE_EXTENSIONS: [&str; 5] = ["smali", "xml", "yml", "yaml", "json"];

pub fn is_editable(relative_path: &str) -> bool {
    let inside_decoded = relative_path
        .strip_prefix("decoded/")
        .is_some_and(|rest| !rest.is_empty() && !rest.starts_with("original/"));
    let extension = relative_path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    inside_decoded
        && !relative_path.contains('\\')
        && extension.is_some_and(|ext| EDITABLE_EXTENSIONS.contains(&ext.as_str()))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn io_error(path: &Path, error: std::io::Error) -> CoreError {
    CoreError::io(format!("reading {}", path.display()), error)
}

fn node(root: &Path, path: &Path) -> CoreResult<FileNode> {
    let metadata = std::fs::metadata(path).map_err(|error| io_error(path, error))?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let children = if metadata.is_dir() {
        children(root, path)?
    } else {
        Vec::new()
    };
    Ok(FileNode {
        name,
        path: relative(root, path),
        is_dir: metadata.is_dir(),
        size: if metadata.is_dir() { 0 } else { metadata.len() },
        children,
    })
}

fn children(root: &Path, dir: &Path) -> CoreResult<Vec<FileNode>> {
    let mut nodes = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|error| io_error(dir, error))? {
        let entry = entry.map_err(|error| io_error(dir, error))?;
        nodes.push(node(root, &entry.path())?);
    }
    nodes.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(nodes)
}

fn classify(name: &str, is_dir: bool) -> GroupId {
    match name {
        "AndroidManifest.xml" | "apktool.yml" if !is_dir => GroupId::Manifest,
        "res" if is_dir => GroupId::Resources,
        "assets" if is_dir => GroupId::Assets,
        "lib" if is_dir => GroupId::NativeLibraries,
        "original" if is_dir => GroupId::Original,
        _ if is_dir && name.starts_with("smali") => GroupId::Smali,
        _ => GroupId::Other,
    }
}

pub fn build_tree(
    project_dir: &Path,
    apk_file: &str,
    decoded_dir: &Path,
    java_sources_dir: &Path,
) -> CoreResult<Vec<TreeGroup>> {
    let order = [
        GroupId::Manifest,
        GroupId::Resources,
        GroupId::Smali,
        GroupId::JavaSources,
        GroupId::Assets,
        GroupId::NativeLibraries,
        GroupId::Original,
        GroupId::Other,
    ];
    let mut groups: Vec<TreeGroup> = order
        .iter()
        .map(|id| TreeGroup {
            id: *id,
            label: id.label().to_string(),
            nodes: Vec::new(),
        })
        .collect();
    let group = |groups: &mut Vec<TreeGroup>, id: GroupId| -> usize {
        groups.iter().position(|g| g.id == id).unwrap_or_default()
    };

    let original = group(&mut groups, GroupId::Original);
    groups[original]
        .nodes
        .push(node(project_dir, &project_dir.join(apk_file))?);

    if decoded_dir.is_dir() {
        for top in children(project_dir, decoded_dir)? {
            let id = classify(&top.name, top.is_dir);
            let index = group(&mut groups, id);
            let flatten = matches!(
                id,
                GroupId::Resources | GroupId::Assets | GroupId::NativeLibraries | GroupId::Original
            );
            if flatten {
                groups[index].nodes.extend(top.children);
            } else {
                groups[index].nodes.push(top);
            }
        }
    }
    if java_sources_dir.is_dir() {
        let index = group(&mut groups, GroupId::JavaSources);
        groups[index].nodes = children(project_dir, java_sources_dir)?;
    }
    groups.retain(|g| g.id != GroupId::Other || !g.nodes.is_empty());
    Ok(groups)
}

pub fn relative_to(root: &Path, path: &Path) -> String {
    relative(root, path)
}

pub fn resolve_inside(project_dir: &Path, relative_path: &str) -> CoreResult<PathBuf> {
    let candidate = Path::new(relative_path);
    let safe = !relative_path.is_empty()
        && candidate
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if !safe {
        return Err(CoreError::InvalidInput(format!(
            "`{relative_path}` is not a path inside the project"
        )));
    }
    let root = project_dir
        .canonicalize()
        .map_err(|error| io_error(project_dir, error))?;
    let joined = root.join(candidate);
    let resolved = joined
        .canonicalize()
        .map_err(|_| CoreError::PathNotFound(joined.clone()))?;
    if !resolved.starts_with(&root) {
        return Err(CoreError::InvalidInput(format!(
            "`{relative_path}` points outside the project"
        )));
    }
    Ok(resolved)
}

pub fn language_for(name: &str) -> &'static str {
    let extension = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match extension.as_deref() {
        Some("xml") => "xml",
        Some("smali") => "smali",
        Some("json") => "json",
        Some("java") => "java",
        Some("yml" | "yaml") => "yaml",
        _ => "plaintext",
    }
}

pub fn read_file(project_dir: &Path, relative_path: &str) -> CoreResult<FileContent> {
    let path = resolve_inside(project_dir, relative_path)?;
    let metadata = std::fs::metadata(&path).map_err(|error| io_error(&path, error))?;
    if metadata.is_dir() {
        return Err(CoreError::InvalidInput(format!(
            "`{relative_path}` is a folder"
        )));
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut content = FileContent {
        editable: false,
        path: relative_path.to_string(),
        language: language_for(&name).to_string(),
        name,
        size: metadata.len(),
        kind: FileKind::TooLarge,
        content: None,
        limit: MAX_VIEW_BYTES,
    };
    if metadata.len() > MAX_VIEW_BYTES {
        return Ok(content);
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    std::fs::File::open(&path)
        .and_then(|file| file.take(MAX_VIEW_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| io_error(&path, error))?;
    let has_nul = bytes[..bytes.len().min(BINARY_SNIFF_BYTES)].contains(&0);
    match String::from_utf8(bytes) {
        Ok(text) if !has_nul => {
            content.kind = FileKind::Text;
            content.content = Some(text);
            content.editable = is_editable(relative_path);
        }
        _ => content.kind = FileKind::Binary,
    }
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, data: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }

    fn sample_project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        touch(&root.join("app.apk"), b"PK");
        let decoded = root.join("decoded");
        touch(&decoded.join("AndroidManifest.xml"), b"<manifest/>");
        touch(&decoded.join("apktool.yml"), b"version: 3.0.3");
        touch(&decoded.join("res/values/strings.xml"), b"<resources/>");
        touch(&decoded.join("smali/com/a/A.smali"), b".class La;");
        touch(&decoded.join("smali_classes2/B.smali"), b".class LB;");
        touch(&decoded.join("assets/data.bin"), &[0, 1, 2]);
        touch(&decoded.join("lib/arm64-v8a/liba.so"), &[0x7f, b'E']);
        touch(&decoded.join("original/AndroidManifest.xml"), &[3, 0, 8, 0]);
        touch(&decoded.join("unknown/kotlin/x.kotlin_builtins"), b"k");
        dir
    }

    #[test]
    fn groups_decoded_output() {
        let dir = sample_project();
        touch(&dir.path().join("java/sources/com/a/A.java"), b"class A {}");
        let groups = build_tree(
            dir.path(),
            "app.apk",
            &dir.path().join("decoded"),
            &dir.path().join("java/sources"),
        )
        .unwrap();
        let summary: Vec<(GroupId, Vec<&str>)> = groups
            .iter()
            .map(|g| (g.id, g.nodes.iter().map(|n| n.name.as_str()).collect()))
            .collect();
        assert_eq!(
            summary,
            vec![
                (
                    GroupId::Manifest,
                    vec!["AndroidManifest.xml", "apktool.yml"]
                ),
                (GroupId::Resources, vec!["values"]),
                (GroupId::Smali, vec!["smali", "smali_classes2"]),
                (GroupId::JavaSources, vec!["com"]),
                (GroupId::Assets, vec!["data.bin"]),
                (GroupId::NativeLibraries, vec!["arm64-v8a"]),
                (GroupId::Original, vec!["app.apk", "AndroidManifest.xml"]),
                (GroupId::Other, vec!["unknown"]),
            ]
        );
        let smali = &groups[2].nodes[0];
        assert_eq!(smali.children[0].path, "decoded/smali/com");
        assert_eq!(groups[3].nodes[0].path, "java/sources/com");
        assert_eq!(groups[6].nodes[0].path, "app.apk");
        assert_eq!(groups[6].nodes[0].size, 2);
    }

    #[test]
    fn undecoded_project_only_lists_the_apk() {
        let dir = tempfile::tempdir().unwrap();
        touch(&dir.path().join("app.apk"), b"PK");
        let groups = build_tree(
            dir.path(),
            "app.apk",
            &dir.path().join("decoded"),
            &dir.path().join("java/sources"),
        )
        .unwrap();
        assert_eq!(groups.len(), 7);
        assert!(groups
            .iter()
            .all(|g| (g.id == GroupId::Original) == !g.nodes.is_empty()));
    }

    #[test]
    fn reads_text_and_classifies_binary_and_large_files() {
        let dir = sample_project();
        let text = read_file(dir.path(), "decoded/smali/com/a/A.smali").unwrap();
        assert_eq!(text.kind, FileKind::Text);
        assert_eq!(text.language, "smali");
        assert_eq!(text.content.as_deref(), Some(".class La;"));
        assert!(text.editable);

        let binary = read_file(dir.path(), "decoded/original/AndroidManifest.xml").unwrap();
        assert_eq!(binary.kind, FileKind::Binary);
        assert!(binary.content.is_none());
        assert!(!binary.editable);

        let big = dir.path().join("decoded/assets/big.txt");
        std::fs::write(&big, vec![b'a'; MAX_VIEW_BYTES as usize + 1]).unwrap();
        let large = read_file(dir.path(), "decoded/assets/big.txt").unwrap();
        assert_eq!(large.kind, FileKind::TooLarge);
        assert!(large.content.is_none());
    }

    #[test]
    fn only_decoded_text_sources_are_editable() {
        for path in [
            "decoded/smali/com/a/A.smali",
            "decoded/smali_classes2/B.smali",
            "decoded/AndroidManifest.xml",
            "decoded/res/values/strings.xml",
            "decoded/apktool.yml",
        ] {
            assert!(is_editable(path), "{path}");
        }
        for path in [
            "decoded/original/AndroidManifest.xml",
            "decoded/assets/data.bin",
            "decoded",
            "java/sources/com/a/A.java",
            "app.apk",
            "project.json",
            "decoded/lib/arm64-v8a/liba.so",
        ] {
            assert!(!is_editable(path), "{path}");
        }
    }

    #[test]
    fn refuses_paths_outside_the_project() {
        let dir = sample_project();
        for bad in ["../etc/passwd", "/etc/passwd", "", "decoded/../../x"] {
            assert_eq!(
                read_file(dir.path(), bad).unwrap_err().code(),
                "invalid_input",
                "{bad}"
            );
        }
        assert_eq!(
            read_file(dir.path(), "decoded/res").unwrap_err().code(),
            "invalid_input"
        );
        assert_eq!(
            read_file(dir.path(), "missing.txt").unwrap_err().code(),
            "path_not_found"
        );
    }
}
