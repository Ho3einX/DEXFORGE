use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestInfo {
    pub package_name: Option<String>,
    pub version_name: Option<String>,
    pub version_code: Option<String>,
    pub min_sdk: Option<String>,
    pub target_sdk: Option<String>,
    pub permissions: Vec<String>,
}

fn attribute(element: &BytesStart, name: &str) -> Result<Option<String>, String> {
    for attr in element.attributes() {
        let attr = attr.map_err(|error| error.to_string())?;
        if attr.key.as_ref() == name.as_bytes() {
            let value = attr
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|error| error.to_string())?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

pub fn parse_manifest(xml: &str) -> Result<ManifestInfo, String> {
    let mut reader = Reader::from_str(xml);
    let mut info = ManifestInfo::default();
    let mut saw_manifest = false;
    loop {
        let event = reader.read_event().map_err(|error| {
            format!(
                "AndroidManifest.xml is not well-formed near byte {}: {error}",
                reader.buffer_position()
            )
        })?;
        let element = match &event {
            Event::Start(element) | Event::Empty(element) => element,
            Event::Eof => break,
            _ => continue,
        };
        match element.name().as_ref() {
            b"manifest" => {
                saw_manifest = true;
                info.package_name = attribute(element, "package")?;
                info.version_code = attribute(element, "android:versionCode")?;
                info.version_name = attribute(element, "android:versionName")?;
            }
            b"uses-sdk" => {
                info.min_sdk = attribute(element, "android:minSdkVersion")?;
                info.target_sdk = attribute(element, "android:targetSdkVersion")?;
            }
            b"uses-permission" | b"uses-permission-sdk-23" => {
                if let Some(name) = attribute(element, "android:name")? {
                    if !info.permissions.contains(&name) {
                        info.permissions.push(name);
                    }
                }
            }
            _ => {}
        }
    }
    if !saw_manifest {
        return Err("AndroidManifest.xml has no <manifest> element".into());
    }
    Ok(info)
}

pub fn merge_apktool_yml(info: &mut ManifestInfo, yml: &str) {
    for line in yml.lines() {
        let Some((key, value)) = line.trim().split_once(':') else {
            continue;
        };
        let value = value.trim().trim_matches(|c| c == '\'' || c == '"');
        if value.is_empty() {
            continue;
        }
        let slot = match key.trim() {
            "minSdkVersion" => &mut info.min_sdk,
            "targetSdkVersion" => &mut info.target_sdk,
            "versionCode" => &mut info.version_code,
            "versionName" => &mut info.version_name,
            _ => continue,
        };
        if slot.is_none() {
            *slot = Some(value.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.example.app" android:versionCode="12" android:versionName="2.0 &amp; beta">
    <uses-sdk android:minSdkVersion="24"/>
    <uses-permission android:name="android.permission.INTERNET"/>
    <uses-permission-sdk-23 android:name="android.permission.CAMERA"/>
    <uses-permission android:name="android.permission.INTERNET"/>
    <application android:label="App"><activity android:name=".Main"/></application>
</manifest>"#;

    #[test]
    fn reads_package_version_sdk_and_permissions() {
        let info = parse_manifest(MANIFEST).unwrap();
        assert_eq!(info.package_name.as_deref(), Some("com.example.app"));
        assert_eq!(info.version_code.as_deref(), Some("12"));
        assert_eq!(info.version_name.as_deref(), Some("2.0 & beta"));
        assert_eq!(info.min_sdk.as_deref(), Some("24"));
        assert_eq!(info.target_sdk, None);
        assert_eq!(
            info.permissions,
            ["android.permission.INTERNET", "android.permission.CAMERA"]
        );
    }

    #[test]
    fn apktool_yml_fills_only_missing_values() {
        let mut info = parse_manifest(MANIFEST).unwrap();
        merge_apktool_yml(
            &mut info,
            "version: 3.0.3\nsdkInfo:\n  minSdkVersion: 21\n  targetSdkVersion: '34'\nversionInfo:\n  versionCode: 99\n  versionName: 1.0\n",
        );
        assert_eq!(info.min_sdk.as_deref(), Some("24"));
        assert_eq!(info.target_sdk.as_deref(), Some("34"));
        assert_eq!(info.version_code.as_deref(), Some("12"));
    }

    #[test]
    fn reports_malformed_xml() {
        assert!(parse_manifest("<manifest><application></manifest>")
            .unwrap_err()
            .contains("not well-formed"));
        assert!(parse_manifest("<resources/>")
            .unwrap_err()
            .contains("no <manifest>"));
    }
}
