# DEXFORGE Architecture

DEXFORGE is a Tauri 2 desktop application. A Rust core owns every operation; a React frontend renders state and sends commands. The scope is the MVP in [MVP.md](MVP.md). This document describes what exists after Phase 1 and where the next phases plug in.

## Repository layout

```
DEXFORGE/
  src/                         React + TypeScript frontend
    components/                Menu bar, status bar, badges, logo
    editors/                   Monaco wrapper and bundled Monaco setup
    hooks/                     Backend bootstrap and toolchain actions
    layouts/                   IDE layout: explorer, editor area, output panel
    pages/                     Welcome, Toolchain Manager, Settings
    panels/                    Explorer, output panel (log and tasks)
    services/                  Typed backend client over Tauri IPC
    stores/                    Zustand application store
    styles/                    Tailwind entry and design tokens
    types/                     TypeScript mirrors of Rust payloads
  src-tauri/                   Cargo workspace and the Tauri app crate
    src/                       App setup, event bridge
      commands/                app, settings, tools, jobs, logs
    crates/dexforge-engine/    Core library with no Tauri dependency
      src/core/                app, errors, events, jobs, logging, process, version
      src/storage/             SQLite, migrations, settings
      src/tools/               tool catalog, locator, detection
      tests/                   integration tests
  scripts/                     fetch-tools.mjs, tools.lock.json, check-comments.mjs
  tests/frontend/              Vitest component tests
  docs/                        MVP scope, specification, guides
```

There are two crates. The Tauri app crate is thin: setup, the event bridge and command handlers. All logic lives in `dexforge-engine`, a plain library with plain modules. It is a separate crate only so that `cargo test` runs quickly on any machine without a webview toolkit. Upcoming modules join it the same way: `project`, `apk`, `smali`, `java`, `build` and `signing`, each a module with plain functions and structs, no trait layers until there is a second implementation.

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

The Tauri app creates `AppCore` at startup, registers it as managed state and forwards every `AppEvent` to the webview on the `dexforge://event` channel. Commands are `async`, so none of them block the window.

### Events

`AppEvent` is serialised as `{ "type": ..., "payload": ... }`: `jobUpdated`, `log`, `toolchainUpdated` and `settingsChanged`. The frontend loads initial state with commands, then applies events to a Zustand store that every panel reads from.

### Jobs and cancellation

`JobManager::spawn(kind, title, task)` runs a task on Tokio with a `JobContext` that reports progress and exposes a cancellation token. The manager races the task against the token, and external processes are started with `kill_on_drop`, so cancelling a job also stops its child process. Finished jobs are recorded in SQLite.

### Errors

`CoreError` covers I/O, database, serialisation, settings validation, tool failures, cancellation, timeouts and internal faults. Each variant has a stable code. Commands return `{ code, message }`, which the UI shows as is.

### Logging and redaction

Every log line passes through `Redactor` before it reaches the ring buffer, the rotating log file or the UI. It masks apksigner and keytool passwords, `password=`/`token:` style values, bearer tokens, URL credentials, PEM private keys, common API token formats, and any secret registered at runtime, such as a keystore password.

### Storage and settings

SQLite runs in WAL mode at `<app data>/dexforge.db` with ordered migrations. Settings have three sections (`editor`, `toolchain`, `logging`), updated with JSON merge patches and validated before they are saved. Recent projects will be a table in the same database in Phase 2.

## Tool manager

`tools/catalog.rs` lists each tool with its executable names, release jar pattern, whether it ships in Android build-tools, how to read its version, the minimum version, whether it needs Java, and installation guidance.

Search order: the path set in Settings, then `JAVA_HOME` for Java, the managed tools folders (Settings, `DEXFORGE_TOOLS_DIR`, `<app data>/tools`), Android SDK build-tools (Settings, `ANDROID_HOME`, `ANDROID_SDK_ROOT`, the Android Studio default), then `PATH`. Every candidate is executed and its version parsed; the report records each candidate checked and why it was accepted or rejected. No tool path is hardcoded.

`ToolManager::resolve(id)` returns the command to run (`java -jar <jar>` or the executable, with `JAVA_HOME` and `PATH` set). Later modules use it instead of finding tools themselves.

## Frontend

- `services/backend.ts` defines a `BackendClient`. Inside Tauri it calls commands; outside Tauri every call fails with an explanation, so the UI never shows invented data.
- `layouts/IdeLayout.tsx` uses `react-resizable-panels`. Sizes and visibility persist in local storage.
- Monaco is bundled locally with its workers and a `dexforge-dark` theme.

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
