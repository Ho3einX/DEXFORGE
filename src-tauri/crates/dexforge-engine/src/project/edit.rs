use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::error::{CoreError, CoreResult};

use super::files::{is_editable, relative_to, resolve_inside, MAX_VIEW_BYTES};

pub const MAX_SEARCH_MATCHES: usize = 1000;
pub const MAX_QUERY_CHARS: usize = 200;
const PREVIEW_CHARS: usize = 200;
const BINARY_SNIFF_BYTES: u64 = 8000;

fn io_error(action: &str, path: &Path, error: std::io::Error) -> CoreError {
    CoreError::io(format!("{action} {}", path.display()), error)
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> CoreResult<()> {
    let dir = path
        .parent()
        .ok_or_else(|| CoreError::InvalidInput(format!("{} has no folder", path.display())))?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = dir.join(format!(".{name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    let written = std::fs::File::create(&temp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|_| std::fs::rename(&temp, path));
    if let Err(error) = written {
        if temp.exists() {
            if let Err(cleanup) = std::fs::remove_file(&temp) {
                tracing::warn!(path = %temp.display(), error = %cleanup, "could not remove a temporary file");
            }
        }
        return Err(io_error("writing", path, error));
    }
    Ok(())
}

fn looks_binary(path: &Path) -> CoreResult<bool> {
    let mut head = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(BINARY_SNIFF_BYTES).read_to_end(&mut head))
        .map_err(|error| io_error("reading", path, error))?;
    let invalid_utf8 = std::str::from_utf8(&head)
        .err()
        .is_some_and(|error| error.error_len().is_some());
    Ok(head.contains(&0) || invalid_utf8)
}

pub fn write_file(project_dir: &Path, relative_path: &str, content: &str) -> CoreResult<()> {
    let read_only = || {
        CoreError::InvalidInput(format!(
            "`{relative_path}` is read-only. Only Smali, XML, YAML and JSON files of the decoded project can be edited"
        ))
    };
    if !is_editable(relative_path) {
        return Err(read_only());
    }
    if content.len() as u64 > MAX_VIEW_BYTES {
        return Err(CoreError::InvalidInput(format!(
            "`{relative_path}` would be larger than the {} MB editor limit",
            MAX_VIEW_BYTES / 1024 / 1024
        )));
    }
    let path = resolve_inside(project_dir, relative_path)?;
    let root = project_dir
        .canonicalize()
        .map_err(|error| io_error("reading", project_dir, error))?;
    if !is_editable(&relative_to(&root, &path)) {
        return Err(read_only());
    }
    if !path.is_file() {
        return Err(CoreError::InvalidInput(format!(
            "`{relative_path}` is not a file"
        )));
    }
    if looks_binary(&path)? {
        return Err(CoreError::InvalidInput(format!(
            "`{relative_path}` holds binary data and cannot be saved as text"
        )));
    }
    atomic_write(&path, content.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchMatch {
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub query: String,
    pub case_sensitive: bool,
    pub files_searched: usize,
    pub matches: Vec<SearchMatch>,
    pub truncated: bool,
}

fn smali_files(dir: &Path, files: &mut Vec<PathBuf>) -> CoreResult<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|error| io_error("reading", dir, error))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            smali_files(&path, files)?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "smali") {
            files.push(path);
        }
    }
    Ok(())
}

fn preview(line: &str) -> String {
    let trimmed = line.trim();
    if trimmed.chars().count() <= PREVIEW_CHARS {
        trimmed.to_string()
    } else {
        let cut: String = trimmed.chars().take(PREVIEW_CHARS).collect();
        format!("{cut}…")
    }
}

pub fn search_smali(
    project_dir: &Path,
    decoded_dir: &Path,
    query: &str,
    case_sensitive: bool,
    limit: usize,
) -> CoreResult<SearchResults> {
    if query.trim().is_empty() {
        return Err(CoreError::InvalidInput("the search text is empty".into()));
    }
    if query.chars().count() > MAX_QUERY_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "the search text is longer than {MAX_QUERY_CHARS} characters"
        )));
    }
    let mut files = Vec::new();
    if decoded_dir.is_dir() {
        let mut roots: Vec<PathBuf> = std::fs::read_dir(decoded_dir)
            .map_err(|error| io_error("reading", decoded_dir, error))?
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("smali"))
            })
            .collect();
        roots.sort();
        for root in roots {
            smali_files(&root, &mut files)?;
        }
    }

    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };
    let mut results = SearchResults {
        query: query.to_string(),
        case_sensitive,
        files_searched: 0,
        matches: Vec::new(),
        truncated: false,
    };
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            tracing::warn!(path = %file.display(), "skipped a Smali file that is not UTF-8 text");
            continue;
        };
        results.files_searched += 1;
        let path = relative_to(project_dir, &file);
        for (index, line) in text.lines().enumerate() {
            let haystack = if case_sensitive {
                line.to_string()
            } else {
                line.to_lowercase()
            };
            let Some(offset) = haystack.find(&needle) else {
                continue;
            };
            if results.matches.len() >= limit {
                results.truncated = true;
                return Ok(results);
            }
            results.matches.push(SearchMatch {
                path: path.clone(),
                line: index as u32 + 1,
                column: haystack[..offset].chars().count() as u32 + 1,
                preview: preview(line),
            });
        }
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, data: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let decoded = dir.path().join("decoded");
        touch(
            &decoded.join("smali/com/a/A.smali"),
            b".class public La/A;\n.method public run()V\n    const-string v0, \"Hello\"\n.end method\n",
        );
        touch(
            &decoded.join("smali_classes2/B.smali"),
            b".class LB;\n    invoke-static {}, La/A;->run()V\n",
        );
        touch(&decoded.join("res/values/strings.xml"), b"<resources/>");
        touch(&decoded.join("original/AndroidManifest.xml"), &[3, 0, 8, 0]);
        touch(&decoded.join("assets/notes.json"), b"{}");
        touch(&decoded.join("assets/blob.json"), &[0, 1, 2, 3]);
        touch(&dir.path().join("java/sources/A.java"), b"class A {}");
        touch(&dir.path().join("project.json"), b"{}");
        dir
    }

    #[test]
    fn saves_atomically_and_leaves_no_temporary_files() {
        let dir = project();
        let path = "decoded/smali/com/a/A.smali";
        write_file(dir.path(), path, ".class public La/A;\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.path().join(path)).unwrap(),
            ".class public La/A;\n"
        );
        let leftovers: Vec<_> = std::fs::read_dir(dir.path().join("decoded/smali/com/a"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(leftovers, ["A.smali"]);
        write_file(
            dir.path(),
            "decoded/res/values/strings.xml",
            "<resources></resources>",
        )
        .unwrap();
        write_file(dir.path(), "decoded/assets/notes.json", "{\"a\":1}").unwrap();
    }

    #[test]
    fn rejects_traversal_and_read_only_targets() {
        let dir = project();
        for bad in [
            "../outside.smali",
            "decoded/../../outside.smali",
            "/etc/passwd",
            "decoded/smali/../../project.json",
            "",
        ] {
            assert_eq!(
                write_file(dir.path(), bad, "x").unwrap_err().code(),
                "invalid_input",
                "{bad}"
            );
        }
        for read_only in [
            "java/sources/A.java",
            "project.json",
            "decoded/original/AndroidManifest.xml",
            "decoded/assets/blob.json",
        ] {
            assert_eq!(
                write_file(dir.path(), read_only, "x").unwrap_err().code(),
                "invalid_input",
                "{read_only}"
            );
        }
        assert_eq!(
            write_file(dir.path(), "decoded/smali/New.smali", "x")
                .unwrap_err()
                .code(),
            "path_not_found"
        );
        assert_eq!(
            std::fs::read(dir.path().join("decoded/assets/blob.json")).unwrap(),
            [0, 1, 2, 3]
        );
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinks_that_lead_to_read_only_files() {
        let dir = project();
        std::os::unix::fs::symlink(
            dir.path().join("java/sources/A.java"),
            dir.path().join("decoded/smali/Link.smali"),
        )
        .unwrap();
        assert_eq!(
            write_file(dir.path(), "decoded/smali/Link.smali", "x")
                .unwrap_err()
                .code(),
            "invalid_input"
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("java/sources/A.java")).unwrap(),
            "class A {}"
        );
    }

    #[test]
    fn rejects_content_above_the_limit() {
        let dir = project();
        let big = "a".repeat(MAX_VIEW_BYTES as usize + 1);
        assert_eq!(
            write_file(dir.path(), "decoded/smali/com/a/A.smali", &big)
                .unwrap_err()
                .code(),
            "invalid_input"
        );
    }

    #[test]
    fn searches_every_smali_folder() {
        let dir = project();
        let decoded = dir.path().join("decoded");
        let results = search_smali(dir.path(), &decoded, "la/a;", false, 100).unwrap();
        assert_eq!(results.files_searched, 2);
        let found: Vec<(&str, u32, u32)> = results
            .matches
            .iter()
            .map(|m| (m.path.as_str(), m.line, m.column))
            .collect();
        assert_eq!(
            found,
            [
                ("decoded/smali/com/a/A.smali", 1, 15),
                ("decoded/smali_classes2/B.smali", 2, 23),
            ]
        );
        assert_eq!(
            results.matches[1].preview,
            "invoke-static {}, La/A;->run()V"
        );
        assert!(!results.truncated);

        let exact = search_smali(dir.path(), &decoded, "hello", true, 100).unwrap();
        assert!(exact.matches.is_empty());
        let limited = search_smali(dir.path(), &decoded, "a", false, 1).unwrap();
        assert_eq!(limited.matches.len(), 1);
        assert!(limited.truncated);
        assert_eq!(
            search_smali(dir.path(), &decoded, "  ", false, 10)
                .unwrap_err()
                .code(),
            "invalid_input"
        );
    }
}
