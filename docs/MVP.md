# DEXFORGE MVP

DEXFORGE starts as a small, fast APK workbench rather than the full IDE described in [SPEC.md](SPEC.md). The specification stays as the long-term vision; this document is the scope we build now. When the two disagree, this document wins until the MVP ships.

Guiding rules: keep it simple, keep the UI clean and compact, put code quality and usability first, and never fake a feature. Anything not built yet is disabled and labelled as coming in a later phase.

## In scope

| Area | What the user can do | Backed by |
| --- | --- | --- |
| Open APK | Open an `.apk` and see package name, version name and code, min and target SDK, permissions, the DEX files it contains, and a file tree of the project | Rust zip reading plus the manifest decoded by Apktool |
| Manifest and resources | View the decoded `AndroidManifest.xml` and resource files | `apktool d` |
| Smali | Edit the Smali Apktool decodes in Monaco with Smali syntax highlighting, multiple tabs, find and replace, go to line, save, per-file validation and search across all Smali files; regenerate one DEX or all of them from the original APK | `apktool d` (editable `smali*/` folders), `baksmali d` (regenerate), `smali a` (validate) |
| Java (read only) | Browse JADX output for the APK; Java files open read only | `jadx` |
| Rebuild | Rebuild the APK from the decoded project, align it, sign it with the user's own keystore, and verify the signature | `apktool b` (with `smali a` for DEX), `zipalign`, `apksigner sign`, `apksigner verify` |
| Toolchain manager | Detect Java, JADX, Apktool, Smali, Baksmali, apksigner, zipalign and AAPT2, check versions, explain how to fix anything missing, and override paths | Tool manager |
| Settings and recent projects | Editor, toolchain and logging settings; a list of recently opened projects | SQLite |
| Build log | A bottom panel with the live log and task progress for every background job | Event bus and job manager |

Keystore passwords are passed to apksigner without being written to disk or logs; the log redactor masks them.

## Out of scope for now

Plugins and WASI, AI assistance, graphs and Cytoscape, DEX and APK diff, the security analyzer, Java recompilation and Java/Smali hybrid mapping, XAPK and split APKs, build profiles and build history, and a custom DEX parser. These stay in SPEC.md for later.

## Layout

A compact IDE layout: menu bar on top, the explorer (project file tree) on the left, editor tabs in the centre, the log and task panel at the bottom, and a status bar. There is no right sidebar. Both side panels can be resized and collapsed, and the layout is remembered.

## Phases

1. **Architecture and shell (done).** Rust core with jobs, events, logging with redaction, SQLite settings, the tool manager, Tauri commands, the IDE shell with Welcome, Toolchain Manager, Settings and the log panel.
2. **Open APK (done).** Import into a project workspace, APK info, file tree, recent projects, `apktool d`, and viewing the manifest and resources.
3. **Smali and Java view (done).** The Smali editor with tabs, dirty tracking, save and save all, find and replace, go to line, smali validation markers and search across Smali files; `baksmali` regeneration per DEX; JADX output, cached and read only.
4. **Rebuild and sign.** `apktool b`, `zipalign`, signing with a user keystore and verification, with per-step errors in the log.

Each phase is tested, committed and pushed before the next begins.
