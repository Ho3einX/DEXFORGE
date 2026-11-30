# Changelog

All notable changes to DEXFORGE are recorded here. The project follows [Semantic Versioning](https://semver.org/) and the format of [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased] - MVP Phase 2: APK project manager

### Added

- Open APK from File > Open APK… (Ctrl+O), the Welcome screen or the explorer. The APK is validated, copied into a per-project folder under `<app data>/projects/<id>/` and described by `project.json`.
- Recent projects in a new `recent_projects` SQLite table (migration 3), listed on Welcome and under File > Open Recent. Projects can be reopened, and removed from the list without deleting files; missing project folders are flagged.
- APK summary read in Rust from the zip: `classesN.dex` files with size, DEX version from the header magic and `class_defs` count from the header, native libraries grouped by ABI, assets, resources, `resources.arsc` and other entries.
- `apktool d` as a cancellable background job resolved through the tool manager, with streamed log lines, phase-based progress and output written to a temporary folder that only replaces `decoded/` on success. Apktool uses a framework folder inside the app data. A missing Apktool fails with `tool_not_found` and a link to the Toolchain Manager.
- Decoded `AndroidManifest.xml` parsed with quick-xml for package, version name and code, min and target SDK and permissions, with `apktool.yml` filling SDK and version values the manifest no longer carries.
- Project info view with manifest details, contents, a DEX table, permissions, native libraries and decode status (progress, cancel, retry, decode again).
- Explorer file tree grouped as Manifest, Resources, Smali, Assets, Native Libraries and Original, plus Other for anything Apktool leaves elsewhere, with filtering by name.
- Read-only Monaco tabs for XML, Smali (new Monarch tokenizer), YAML and JSON. Binary files and files above 2 MB show an explanation instead of content; paths outside the project are refused.
- New error codes `invalid_apk`, `project_not_found` and `invalid_input`; failed project commands are logged and shown in the UI.
- Streaming process runner (`run_process_streaming`) for long tool runs.
- Tests: DEX header, manifest, `apktool.yml`, zip summary, tree, file reader and recent-project unit tests; integration tests for import, reopen, invalid APKs and a missing Apktool; and a real `apktool d` test on a tiny APK generated at test time with javac, d8 and aapt2 from sources in `tests/fixtures/tiny-apk` (skipped with a message when the tools are absent). Vitest tests for the explorer, tree filter, info view, file tabs, Welcome and the File menu.

### Changed

- `tool_not_found` errors now tell the user to open Tools > Toolchain Manager.

### Not yet available

- Smali editing and saving, baksmali, the JADX Java view, rebuild, alignment and signing. These stay disabled and labelled as coming in a later phase.

## [0.1.0] - MVP Phase 1: architecture, shell, toolchain manager and settings

### Added

- MVP scope in `docs/MVP.md`; the full specification stays in `docs/SPEC.md` as the long-term vision.
- Cargo workspace in `src-tauri`: a thin Tauri 2 app crate (`dexforge`) and a core library (`dexforge-engine`) with plain `core`, `storage` and `tools` modules that tests run without a webview.
- Tokio job manager with progress events, cancellation and job history; structured `CoreError` with stable codes; an event bus bridged to the frontend on `dexforge://event`.
- Process runner with timeouts, cancellation, `kill_on_drop` and hidden console windows on Windows.
- Logging on `tracing` with a ring buffer, rotating log file, runtime level changes and secret redaction (apksigner and keytool passwords, key/value secrets, bearer tokens, API token shapes, URL credentials, PEM private keys and runtime-registered secrets).
- SQLite storage with versioned migrations and typed, validated settings (editor, toolchain, logging).
- Tool manager that detects Java, JADX, Apktool, Smali, Baksmali, apksigner, zipalign and AAPT2 without hardcoded paths, checks versions, and gives installation guidance.
- `scripts/fetch-tools.mjs` with `scripts/tools.lock.json`: downloads pinned JADX 1.5.7, Apktool 3.0.3, Smali 3.0.10 and Baksmali 3.0.10 and verifies their SHA-256 checksums.
- Tauri commands for app info, settings, toolchain detection, tool path overrides, jobs and logs.
- Compact React, TypeScript, Vite and Tailwind shell: menu bar, explorer, editor area, log and tasks panel with persisted layout, Monaco, Welcome, Toolchain Manager (with per-tool probe details) and Settings.
- Rust unit and integration tests, Vitest component tests and a comment-rule checker (`npm run lint:comments`).
- README, architecture, Windows build guide, contributing guide and a short plugin design note.

### Not yet available

- Opening APKs, the file tree, Smali editing, the Java view, rebuild, alignment and signing. These entries are disabled and labelled as coming in a later phase.
