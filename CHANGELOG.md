# Changelog

All notable changes to DEXFORGE are recorded here. The project follows [Semantic Versioning](https://semver.org/) and the format of [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased] - MVP Phase 3: Smali editor and JADX Java view

### Added

- Editable Smali: the `decoded/smali*/` folders Apktool writes are the single editable source that the rebuild will assemble. Smali, XML, YAML and JSON files of the decoded project open as editable Monaco tabs; everything else, including JADX output, stays read only.
- `project_write_file`: saves only existing text files under `decoded/` (not `decoded/original/`), with the same path checks as reading plus a check of the resolved path, a 2 MB limit and an atomic write through a temporary file and rename. Saves are refused while a decode or disassembly is rewriting the project.
- Modified-file tracking in `project.json` (`modifiedFiles`), shown in the explorer (M for saved edits, a dot for unsaved ones) and on the project page.
- Dirty markers on tabs, Ctrl+S save, Ctrl+Shift+S and File > Save All, and an in-app prompt (Save, Don't Save or Discard, Cancel) before closing a tab, the project, opening another project, or closing the window with unsaved changes.
- Monaco find and replace, go to line, hover and error navigation, bundled from Monaco's feature modules.
- Smali validation after each save: `smali a` assembles the saved file on its own and its `file[line,col]` errors become Monaco markers. Output that cannot be parsed is shown as is, and a missing Smali tool is reported instead of claiming the file is valid.
- Search across all Smali files (Project > Find in Smali Files, Ctrl+Shift+F) in a new Search tab of the output panel; results are grouped by file and open at their line.
- `baksmali d` regeneration as the cancellable `project.disassemble` job, for one DEX (from the DEX table) or all of them, straight from the original APK without decoding resources again. Output is staged in `smali.partial/` and swapped in only after every DEX succeeds; the previous folders are restored if the swap fails.
- Saved edits are never replaced silently: decoding again or regenerating Smali fails with the new `edits_would_be_lost` error until the user confirms in a prompt that lists the affected files.
- JADX Java view: the cancellable `project.java` job runs `jadx --no-res` into `java.partial/` and moves it to `java/` when sources were written, with progress from JADX's output. Runs with partial decompilation failures are kept and the failure count is shown. The output is cached by the APK's SHA-256 and reused when it is current.
- Java Sources group in the explorer with a Decompile with JADX action; Java files open read only with a note that Java recompilation is not part of the MVP.
- Project menu with Find in Smali Files, Decode Again, Disassemble Smali and Decompile to Java; the project page shows the status of all three jobs with cancel and retry.
- Tests: atomic save, path traversal and symlink rejection, read-only targets, modified-file tracking and the edit guards, smali diagnostics parsing, folder swap and rollback, JADX progress, error count and cache, Smali search; integration tests with the tiny APK fixture that run real baksmali, smali and JADX jobs (including cancellation) when the tools are installed and print SKIPPED otherwise. Vitest tests for dirty tabs, the save flow, failed saves, validation, the unsaved-close prompts, replacing saved edits, the read-only Java view and search results.

### Changed

- JADX jars are launched as `java -cp <jar> jadx.cli.JadxCLI`; `java -jar` on the `-all` jar starts the GUI.
- `project_decode` takes an optional `overwriteEdits` flag.
- Test helpers shared by the integration tests moved to `tests/common`.
- The window capability now includes `core:window:allow-destroy`, needed to close the window after the unsaved-changes prompt.

### Not yet available

- Rebuild (`apktool b`), alignment, signing and verification. These stay disabled and labelled as coming in the next phase.

## MVP Phase 2: APK project manager (unreleased, pushed as 50bb376)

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
