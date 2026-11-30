# DEXFORGE Architecture

DEXFORGE is a Tauri 2 desktop application. A Rust core owns every operation; a React frontend renders state and sends commands. The scope is the MVP in [MVP.md](MVP.md). This document describes what exists after Phase 2 and where the next phases plug in.

## Repository layout

```
DEXFORGE/
  src/                         React + TypeScript frontend
    components/                Menu bar, status bar, badges, logo
    editors/                   Monaco wrapper and bundled Monaco setup
    hooks/                     Backend bootstrap and toolchain actions
    layouts/                   IDE layout: explorer, editor area, output panel
    pages/                     Welcome, Toolchain Manager, Settings, Project (info view and file tabs)
    panels/                    Explorer and project tree, output panel (log and tasks)
    services/                  Typed backend client over Tauri IPC
    stores/                    Zustand application store
    styles/                    Tailwind entry and design tokens
    types/                     TypeScript mirrors of Rust payloads
  src-tauri/                   Cargo workspace and the Tauri app crate
    src/                       App setup, event bridge
      commands/                app, settings, tools, jobs, logs
    crates/dexforge-engine/    Core library with no Tauri dependency
      src/core/                app, errors, events, jobs, logging, process, version
      src/storage/             SQLite, migrations, settings, recent projects
      src/tools/               tool catalog, locator, detection
      src/apk/                 zip summary, DEX header, manifest parsing
      src/project/             project workspace, apktool decode, file tree and reader
      tests/                   integration tests and fixture sources
  scripts/                     fetch-tools.mjs, tools.lock.json, check-comments.mjs
  tests/frontend/              Vitest component tests
  docs/                        MVP scope, specification, guides
```

There are two crates. The Tauri app crate is thin: setup, the event bridge and command handlers. All logic lives in `dexforge-engine`, a plain library with plain modules. It is a separate crate only so that `cargo test` runs quickly on any machine without a webview toolkit. Upcoming modules join it the same way: `smali`, `java`, `build` and `signing`, each a module with plain functions and structs, no trait layers until there is a second implementation.

## Runtime model

`AppCore` (`core/app.rs`) wires everything together:

| Part | Responsibility |
| --- | --- |
| `EventBus` | Tokio broadcast channel of `AppEvent` values |
| `LoggingEngine` | `tracing` layer that redacts, buffers, writes the log file and publishes log events |
| `Database` | SQLite connection with versioned migrations |
| `SettingsManager` | Typed settings, JSON merge patches, validation, change events |
| `JobManager` | Background jobs with progress, cancellation and history |
| `ToolManager` | Finds, probes and reports external tools, and builds their command lines |
| `ProjectManager` | Imports APKs into project folders, runs `apktool d`, lists recent projects, builds the file tree and reads files |

The Tauri app creates `AppCore` at startup, registers it as managed state and forwards every `AppEvent` to the webview on the `dexforge://event` channel. Commands are `async`, so none of them block the window.

### Events

`AppEvent` is serialised as `{ "type": ..., "payload": ... }`: `jobUpdated`, `log`, `toolchainUpdated`, `settingsChanged` and `projectUpdated`. The frontend loads initial state with commands, then applies events to a Zustand store that every panel reads from.

### Jobs and cancellation

`JobManager::spawn(kind, title, task)` runs a task on Tokio with a `JobContext` that reports progress and exposes a cancellation token. The manager races the task against the token, and external processes are started with `kill_on_drop`, so cancelling a job also stops its child process. Finished jobs are recorded in SQLite. `run_process_streaming` hands each output line to a callback while the process runs, which long tool jobs use for logging and progress.

### Errors

`CoreError` covers I/O, database, serialisation, settings validation, tool failures, invalid APKs, missing projects, invalid input, cancellation, timeouts and internal faults. Each variant has a stable code. Commands return `{ code, message }`, which the UI shows as is.

### Logging and redaction

Every log line passes through `Redactor` before it reaches the ring buffer, the rotating log file or the UI. It masks apksigner and keytool passwords, `password=`/`token:` style values, bearer tokens, URL credentials, PEM private keys, common API token formats, and any secret registered at runtime, such as a keystore password.

### Storage and settings

SQLite runs in WAL mode at `<app data>/dexforge.db` with ordered migrations. Settings have three sections (`editor`, `toolchain`, `logging`), updated with JSON merge patches and validated before they are saved. Recent projects live in the `recent_projects` table (migration 3).

## Tool manager

`tools/catalog.rs` lists each tool with its executable names, release jar pattern, whether it ships in Android build-tools, how to read its version, the minimum version, whether it needs Java, and installation guidance.

Search order: the path set in Settings, then `JAVA_HOME` for Java, the managed tools folders (Settings, `DEXFORGE_TOOLS_DIR`, `<app data>/tools`), Android SDK build-tools (Settings, `ANDROID_HOME`, `ANDROID_SDK_ROOT`, the Android Studio default), then `PATH`. Every candidate is executed and its version parsed; the report records each candidate checked and why it was accepted or rejected. No tool path is hardcoded.

`ToolManager::resolve(id)` returns the command to run (`java -jar <jar>` or the executable, with `JAVA_HOME` and `PATH` set). Later modules use it instead of finding tools themselves.

## APK projects

`ProjectManager::import` reads the APK with the `zip` crate before copying anything. It rejects files that are not zip archives or have no `AndroidManifest.xml`, and records an `ApkSummary`: each root `classesN.dex` with its size and a header parsed by `apk/dex.rs` (magic and version, endian tag, file size, `class_defs` count), native libraries by ABI, and counts and sizes for assets, resources and other entries. A DEX with a bad header is listed with its error instead of failing the import.

Each project is a folder under `<app data>/projects/<id>/`:

```
project.json      Project metadata, APK summary and parsed manifest
<name>.apk        Copy of the imported APK
decoded/          apktool d output
```

Decoding is the `project.decode` job. It resolves Apktool through `ToolManager` (detecting the toolchain first if it has never run), runs `apktool d -f -p <app data>/apktool-framework -o decoded.partial <apk>`, streams Apktool's output into the log, turns its phase lines into progress, and only replaces `decoded/` once Apktool succeeds. Starting a decode while one is running returns the running job. Afterwards `apk/manifest.rs` reads the decoded manifest with quick-xml, `apktool.yml` fills SDK and version values that Apktool moves out of the manifest, `project.json` is rewritten and a `projectUpdated` event is published. A manifest that cannot be parsed is stored as `manifestError` and shown in the UI.

`files.rs` groups the decoded folder as Manifest (`AndroidManifest.xml`, `apktool.yml`), Resources (`res/`), Smali (`smali*/`), Assets, Native Libraries (`lib/`), Original (the imported APK and `original/`) and Other for anything else. `read_file` accepts only relative paths that resolve inside the project, returns text up to 2 MB, and reports binary or larger files by kind and size.

## Frontend

- `services/backend.ts` defines a `BackendClient`. Inside Tauri it calls commands; outside Tauri every call fails with an explanation, so the UI never shows invented data.
- `layouts/IdeLayout.tsx` uses `react-resizable-panels`. Sizes and visibility persist in local storage.
- Monaco is bundled locally with its workers and a `dexforge-dark` theme. XML, JSON and YAML use Monaco's languages; Smali uses the Monarch tokenizer in `editors/smaliLanguage.ts`.
- `hooks/useProjectActions.ts` holds the project flows (open, reopen, decode, cancel, open file). The project, tree, recent list, decode job and editor tabs live in the Zustand store. Every failure lands in a dismissible error bar or in the view it belongs to.

### Design tokens

| Token | Value |
| --- | --- |
| Primary background | `#0B1120` |
| Secondary background | `#111827` |
| Panel background | `#172033` |
| Primary blue | `#2563EB` |
| Bright blue accent | `#3B82F6` |
| Primary text | `#F8FAFC` |
| Secondary text | `#94A3B8` |
| Border | `#263449` |
| Success | `#22C55E` |
| Warning | `#F59E0B` |
| Error | `#EF4444` |

## Security notes

- The webview runs under a strict CSP, and IPC is limited to the registered commands plus `core:default`, `core:window:allow-close` and `dialog:allow-open`.
- Tool probes run without stdin and with a timeout; their output is truncated and redacted before it is stored or shown.
