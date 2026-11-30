pub mod dex;
pub mod manifest;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::core::error::{CoreError, CoreResult};

pub use dex::{parse_header, DexHeader};
pub use manifest::{merge_apktool_yml, parse_manifest, ManifestInfo};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DexFile {
    pub name: String,
    pub size: u64,
    pub header: Option<DexHeader>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeLibrary {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeAbi {
    pub abi: String,
    pub libraries: Vec<NativeLibrary>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryGroup {
    pub count: usize,
    pub total_size: u64,
}

impl EntryGroup {
    fn add(&mut self, size: u64) {
        self.count += 1;
        self.total_size += size;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkSummary {
    pub file_size: u64,
    pub entry_count: usize,
    pub dex_files: Vec<DexFile>,
    pub native_abis: Vec<NativeAbi>,
    pub assets: EntryGroup,
    pub resources: EntryGroup,
    pub has_resource_table: bool,
    pub other: EntryGroup,
}

fn dex_index(name: &str) -> Option<u32> {
    let number = name.strip_prefix("classes")?.strip_suffix(".dex")?;
    if number.is_empty() {
        Some(1)
    } else {
        number.parse().ok().filter(|n| *n >= 2)
    }
}

fn invalid(path: &Path, error: impl std::fmt::Display) -> CoreError {
    CoreError::InvalidApk(format!("{}: {error}", path.display()))
}

pub fn read_summary(path: &Path) -> CoreResult<ApkSummary> {
    let file = File::open(path)
        .map_err(|error| CoreError::io(format!("opening {}", path.display()), error))?;
    let file_size = file
        .metadata()
        .map_err(|error| CoreError::io(format!("reading {}", path.display()), error))?
        .len();
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|error| invalid(path, format!("not a readable zip archive ({error})")))?;

    let mut has_manifest = false;
    let mut has_resource_table = false;
    let mut dex_files: Vec<(u32, DexFile)> = Vec::new();
    let mut abis: BTreeMap<String, Vec<NativeLibrary>> = BTreeMap::new();
    let mut assets = EntryGroup::default();
    let mut resources = EntryGroup::default();
    let mut other = EntryGroup::default();

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| invalid(path, format!("entry {index} is unreadable ({error})")))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        let size = entry.size();
        if let Some(order) = dex_index(&name) {
            let mut header = Vec::with_capacity(dex::DEX_HEADER_SIZE);
            let read = entry
                .by_ref()
                .take(dex::DEX_HEADER_SIZE as u64)
                .read_to_end(&mut header);
            let parsed = read
                .map_err(|error| format!("could not be read: {error}"))
                .and_then(|_| parse_header(&header));
            if let Err(error) = &parsed {
                tracing::warn!(dex = %name, error = %error, "DEX header could not be parsed");
            }
            dex_files.push((
                order,
                DexFile {
                    name,
                    size,
                    header: parsed.as_ref().ok().cloned(),
                    error: parsed.err(),
                },
            ));
        } else if name == "AndroidManifest.xml" {
            has_manifest = true;
        } else if name == "resources.arsc" {
            has_resource_table = true;
        } else if let Some(rest) = name.strip_prefix("lib/") {
            match rest.split_once('/') {
                Some((abi, library)) if !abi.is_empty() && !library.is_empty() => {
                    abis.entry(abi.to_string())
                        .or_default()
                        .push(NativeLibrary {
                            name: library.to_string(),
                            size,
                        });
                }
                _ => other.add(size),
            }
        } else if name.starts_with("assets/") {
            assets.add(size);
        } else if name.starts_with("res/") {
            resources.add(size);
        } else {
            other.add(size);
        }
    }

    if !has_manifest {
        return Err(invalid(path, "the archive has no AndroidManifest.xml"));
    }
    dex_files.sort_by_key(|(order, _)| *order);
    Ok(ApkSummary {
        file_size,
        entry_count: archive.len(),
        dex_files: dex_files.into_iter().map(|(_, dex)| dex).collect(),
        native_abis: abis
            .into_iter()
            .map(|(abi, mut libraries)| {
                libraries.sort_by(|a, b| a.name.cmp(&b.name));
                NativeAbi { abi, libraries }
            })
            .collect(),
        assets,
        resources,
        has_resource_table,
        other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn write_zip(path: &Path, entries: &[(&str, Vec<u8>)]) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn summarises_dex_native_assets_and_resources() {
        let dir = tempfile::tempdir().unwrap();
        let apk = dir.path().join("app.apk");
        write_zip(
            &apk,
            &[
                ("AndroidManifest.xml", b"<manifest/>".to_vec()),
                ("classes2.dex", dex::synthetic_header("039", 7, 112)),
                ("classes.dex", dex::synthetic_header("035", 3, 112)),
                ("classes10.dex", b"garbage".to_vec()),
                ("resources.arsc", vec![0; 4]),
                ("res/layout/main.xml", vec![0; 10]),
                ("assets/data.bin", vec![1; 5]),
                ("lib/arm64-v8a/libz.so", vec![0; 8]),
                ("lib/arm64-v8a/liba.so", vec![0; 2]),
                ("lib/x86_64/liba.so", vec![0; 2]),
                ("META-INF/MANIFEST.MF", vec![0; 3]),
            ],
        );
        let summary = read_summary(&apk).unwrap();
        assert_eq!(summary.entry_count, 11);
        let names: Vec<_> = summary.dex_files.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["classes.dex", "classes2.dex", "classes10.dex"]);
        assert_eq!(summary.dex_files[0].header.as_ref().unwrap().class_defs, 3);
        assert_eq!(summary.dex_files[1].header.as_ref().unwrap().version, "039");
        assert!(summary.dex_files[2]
            .error
            .as_ref()
            .unwrap()
            .contains("shorter"));
        assert_eq!(summary.native_abis.len(), 2);
        assert_eq!(summary.native_abis[0].abi, "arm64-v8a");
        assert_eq!(summary.native_abis[0].libraries[0].name, "liba.so");
        assert_eq!(
            summary.assets,
            EntryGroup {
                count: 1,
                total_size: 5
            }
        );
        assert_eq!(summary.resources.count, 1);
        assert!(summary.has_resource_table);
        assert_eq!(summary.other.count, 1);
    }

    #[test]
    fn rejects_non_zip_and_manifestless_archives() {
        let dir = tempfile::tempdir().unwrap();
        let text = dir.path().join("text.apk");
        std::fs::write(&text, "not a zip").unwrap();
        assert_eq!(read_summary(&text).unwrap_err().code(), "invalid_apk");

        let empty = dir.path().join("empty.apk");
        write_zip(
            &empty,
            &[("classes.dex", dex::synthetic_header("035", 0, 112))],
        );
        let error = read_summary(&empty).unwrap_err();
        assert!(error.to_string().contains("no AndroidManifest.xml"));
    }

    #[test]
    fn recognises_only_root_classes_dex_names() {
        assert_eq!(dex_index("classes.dex"), Some(1));
        assert_eq!(dex_index("classes3.dex"), Some(3));
        assert_eq!(dex_index("classes1.dex"), None);
        assert_eq!(dex_index("assets/classes.dex"), None);
        assert_eq!(dex_index("classesX.dex"), None);
    }
}
