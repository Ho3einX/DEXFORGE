use serde::{Deserialize, Serialize};

use crate::core::version::Version;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolId {
    Java,
    Jadx,
    Apktool,
    Smali,
    Baksmali,
    Apksigner,
    Zipalign,
    Aapt2,
}

impl ToolId {
    pub const ALL: [ToolId; 8] = [
        ToolId::Java,
        ToolId::Jadx,
        ToolId::Apktool,
        ToolId::Smali,
        ToolId::Baksmali,
        ToolId::Apksigner,
        ToolId::Zipalign,
        ToolId::Aapt2,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Java => "java",
            Self::Jadx => "jadx",
            Self::Apktool => "apktool",
            Self::Smali => "smali",
            Self::Baksmali => "baksmali",
            Self::Apksigner => "apksigner",
            Self::Zipalign => "zipalign",
            Self::Aapt2 => "aapt2",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|id| id.as_str().eq_ignore_ascii_case(value.trim()))
    }

    pub fn spec(self) -> &'static ToolSpec {
        CATALOG
            .iter()
            .find(|spec| spec.id == self)
            .expect("every tool id has a catalog entry")
    }
}

impl std::fmt::Display for ToolId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionProbe {
    Args(&'static [&'static str]),
    UsageBanner,
}

#[derive(Debug)]
pub struct ToolSpec {
    pub id: ToolId,
    pub display_name: &'static str,
    pub purpose: &'static str,
    pub executables: &'static [&'static str],
    pub jar_pattern: Option<&'static str>,
    pub jar_main_class: Option<&'static str>,
    pub in_build_tools: bool,
    pub probe: VersionProbe,
    pub version_pattern: &'static str,
    pub min_version: Option<Version>,
    pub requires_java: bool,
    pub guidance: &'static str,
    pub homepage: &'static str,
}

pub const CATALOG: &[ToolSpec] = &[
    ToolSpec {
        id: ToolId::Java,
        display_name: "Java Runtime (JDK)",
        purpose: "Runs JADX, Apktool, Smali, Baksmali and apksigner.",
        executables: &["java"],
        jar_pattern: None,
        jar_main_class: None,
        in_build_tools: false,
        probe: VersionProbe::Args(&["-version"]),
        version_pattern: r#"version\s+"([^"]+)""#,
        min_version: Some(Version::new(17, 0, 0)),
        requires_java: false,
        guidance: "Install a JDK 17 or newer (for example Eclipse Temurin 17 or 21). Then set Settings > Toolchain > Java home to the JDK folder, or set the JAVA_HOME environment variable, or put the JDK bin folder on PATH.",
        homepage: "https://adoptium.net/temurin/releases/",
    },
    ToolSpec {
        id: ToolId::Jadx,
        display_name: "JADX",
        purpose: "Decompiles DEX bytecode to Java source.",
        executables: &["jadx"],
        jar_pattern: Some(r"^jadx-\d+(\.\d+)*-all\.jar$"),
        jar_main_class: Some("jadx.cli.JadxCLI"),
        in_build_tools: false,
        probe: VersionProbe::Args(&["--version"]),
        version_pattern: r"(?m)^\s*v?(\d+\.\d+(?:\.\d+)?)",
        min_version: Some(Version::new(1, 5, 0)),
        requires_java: true,
        guidance: "Run `npm run tools:fetch` to download the pinned JADX release into the managed tools folder, or download jadx-<version>.zip from GitHub, extract it, and point Settings > Toolchain at its lib/jadx-<version>-all.jar or bin/jadx launcher.",
        homepage: "https://github.com/skylot/jadx/releases",
    },
    ToolSpec {
        id: ToolId::Apktool,
        display_name: "Apktool",
        purpose: "Decodes and rebuilds Android resources and AndroidManifest.xml.",
        executables: &["apktool"],
        jar_pattern: Some(r"^apktool([_-]v?\d+(\.\d+)*)?\.jar$"),
        jar_main_class: None,
        in_build_tools: false,
        probe: VersionProbe::Args(&["--version"]),
        version_pattern: r"(?m)^\s*v?(\d+\.\d+(?:\.\d+)?)",
        min_version: Some(Version::new(2, 9, 0)),
        requires_java: true,
        guidance: "Run `npm run tools:fetch`, or download apktool_<version>.jar from the Apktool releases page into the managed tools folder or any folder configured in Settings > Toolchain.",
        homepage: "https://github.com/iBotPeaches/Apktool/releases",
    },
    ToolSpec {
        id: ToolId::Smali,
        display_name: "Smali",
        purpose: "Assembles Smali sources into DEX files.",
        executables: &["smali"],
        jar_pattern: Some(r"^smali-\d+(\.\d+)*(-fat(-release)?)?\.jar$"),
        jar_main_class: None,
        in_build_tools: false,
        probe: VersionProbe::Args(&["--version"]),
        version_pattern: r"(?i)\bsmali\s+v?(\d+\.\d+(?:\.\d+)?)",
        min_version: Some(Version::new(2, 5, 0)),
        requires_java: true,
        guidance: "Run `npm run tools:fetch`, or download smali-<version>-fat-release.jar from the smali releases page into the managed tools folder.",
        homepage: "https://github.com/baksmali/smali/releases",
    },
    ToolSpec {
        id: ToolId::Baksmali,
        display_name: "Baksmali",
        purpose: "Disassembles DEX files into Smali sources.",
        executables: &["baksmali"],
        jar_pattern: Some(r"^baksmali-\d+(\.\d+)*(-fat(-release)?)?\.jar$"),
        jar_main_class: None,
        in_build_tools: false,
        probe: VersionProbe::Args(&["--version"]),
        version_pattern: r"(?i)\bbaksmali\s+v?(\d+\.\d+(?:\.\d+)?)",
        min_version: Some(Version::new(2, 5, 0)),
        requires_java: true,
        guidance: "Run `npm run tools:fetch`, or download baksmali-<version>-fat-release.jar from the smali releases page into the managed tools folder.",
        homepage: "https://github.com/baksmali/smali/releases",
    },
    ToolSpec {
        id: ToolId::Apksigner,
        display_name: "apksigner",
        purpose: "Signs APKs and verifies APK signatures (schemes v1 to v4).",
        executables: &["apksigner"],
        jar_pattern: None,
        jar_main_class: None,
        in_build_tools: true,
        probe: VersionProbe::Args(&["--version"]),
        version_pattern: r"(?m)^\s*(\d+\.\d+(?:\.\d+)?)",
        min_version: None,
        requires_java: true,
        guidance: "apksigner ships with Android SDK Build-Tools. Install Build-Tools 34 or newer and set ANDROID_HOME or Settings > Toolchain > Android SDK root.",
        homepage: "https://developer.android.com/tools/apksigner",
    },
    ToolSpec {
        id: ToolId::Zipalign,
        display_name: "zipalign",
        purpose: "Aligns uncompressed APK entries before signing.",
        executables: &["zipalign"],
        jar_pattern: None,
        jar_main_class: None,
        in_build_tools: true,
        probe: VersionProbe::UsageBanner,
        version_pattern: r"(?i)zip\s+alignment\s+utility",
        min_version: None,
        requires_java: false,
        guidance: "zipalign ships with Android SDK Build-Tools. Install Build-Tools 34 or newer and set ANDROID_HOME or Settings > Toolchain > Android SDK root.",
        homepage: "https://developer.android.com/tools/zipalign",
    },
    ToolSpec {
        id: ToolId::Aapt2,
        display_name: "AAPT2",
        purpose: "Compiles and links Android resources during APK builds.",
        executables: &["aapt2"],
        jar_pattern: None,
        jar_main_class: None,
        in_build_tools: true,
        probe: VersionProbe::Args(&["version"]),
        version_pattern: r"(?i)aapt\)?\s+v?(\d+\.\d+(?:\.\d+)?)",
        min_version: None,
        requires_java: false,
        guidance: "AAPT2 ships with Android SDK Build-Tools. Install Build-Tools 34 or newer and set ANDROID_HOME or Settings > Toolchain > Android SDK root.",
        homepage: "https://developer.android.com/tools/aapt2",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_has_one_entry() {
        for id in ToolId::ALL {
            assert_eq!(CATALOG.iter().filter(|spec| spec.id == id).count(), 1);
            assert_eq!(ToolId::parse(id.as_str()), Some(id));
        }
        assert_eq!(ToolId::parse("JADX"), Some(ToolId::Jadx));
        assert_eq!(ToolId::parse("ida"), None);
    }

    #[test]
    fn jar_patterns_match_release_artifacts() {
        let check = |id: ToolId, name: &str| {
            regex::Regex::new(id.spec().jar_pattern.unwrap())
                .unwrap()
                .is_match(name)
        };
        assert!(check(ToolId::Jadx, "jadx-1.5.7-all.jar"));
        assert!(!check(ToolId::Jadx, "jadx-gui-1.5.7-all.jar"));
        assert!(check(ToolId::Apktool, "apktool_3.0.3.jar"));
        assert!(check(ToolId::Apktool, "apktool.jar"));
        assert!(check(ToolId::Smali, "smali-3.0.10-fat-release.jar"));
        assert!(check(ToolId::Smali, "smali-2.5.2.jar"));
        assert!(!check(ToolId::Smali, "baksmali-3.0.10-fat-release.jar"));
        assert!(check(ToolId::Baksmali, "baksmali-3.0.10-fat.jar"));
    }
}
