# DEXFORGE Architecture

DEXFORGE is a Tauri 2 desktop application. A Rust core owns every operation; a React frontend renders state and sends commands. The scope is the MVP in [MVP.md](MVP.md). This document describes what exists after Phase 3 and where the next phase plugs in.

## Repository layout

```
DEXFORGE/
  src/                         React + TypeScript frontend
    components/                Menu bar, status bar, confirm dialog, badges, logo
    editors/                   Monaco wrapper, model registry and bundled Monaco setup
    hooks/                     Backend bootstrap, project, editor and toolchain actions
    layouts/                   IDE layout: explorer, editor area, output panel
    pages/                     Welcome, Toolchain Manager, Settings, Project (info view and file tabs)
    panels/                    Explorer and project tree, output panel (log, tasks and Smali search)
    services/                  Typed backend client over Tauri IPC
    stores/                    Zustand application store
    styles/                    Tailwind entry and design tokens
    types/                     TypeScript mirrors of Rust payloads
  src-tauri/                   Cargo workspace and the Tauri app crate
    src/                       App setup, event bridge
      commands/                app, settings, tools, jobs, logs
    crates/dexforge-engine/    Core library with no Tauri dependency
      src/core/                app, errors, events, fs helpers, jobs, logging, process, version
      src/storage/             SQLite, migrations, settings, recent projects
      src/tools/               tool catalog, locator, detection
      src/apk/                 zip summary, DEX header, manifest parsing
      src/project/             project workspace, apktool decode, file tree and reader, saving and search
      src/smali.rs             baksmali regeneration and smali validation
      src/java.rs              JADX decompilation and its cache stamp
      tests/                   integration tests, shared helpers and fixture sources
  scripts/                     fetch-tools.mjs, tools.lock.json, check-comments.mjs
  tests/frontend/              Vitest component tests
  docs/                        MVP scope, specification, guides
```

There are two crates. The Tauri app crate is thin: setup, the event bridge and command handlers. All logic lives in `dexforge-engine`, a plain library with plain modules. It is a separate crate only so that `cargo test` runs quickly on any machine without a webview toolkit. `smali` and `java` joined it in Phase 3 as plain modules; `build` and `signing` will follow the same way, with no trait layers until there is a second implementation.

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
| `ProjectManager` | Imports APKs into project folders, runs `apktool d`, `baksmali d` and JADX jobs, lists recent projects, builds the file tree, reads, saves and searches files, validates Smali |

The Tauri app creates `AppCore` at startup, registers it as managed state and forwards every `AppEvent` to the webview on the `dexforge://event` channel. Commands are `async`, so none of them block the window.

### Events

`AppEvent` is serialised as `{ "type": ..., "payload": ... }`: `jobUpdated`, `log`, `toolchainUpdated`, `settingsChanged` and `projectUpdated`. The frontend loads initial state with commands, then applies events to a Zustand store that every panel reads from.

### Jobs and cancellation

`JobManager::spawn(kind, title, task)` runs a task on Tokio with a `JobContext` that reports progress and exposes a cancellation token. The manager races the task against the token, and external processes are started with `kill_on_drop`, so cancelling a job also stops its child process. Finished jobs are recorded in SQLite. `run_process_streaming` hands each output line to a callback while the process runs, which long tool jobs use for logging and progress.

### Errors

`CoreError` covers I/O, database, serialisation, settings validation, tool failures, invalid APKs, missing projects, invalid input, saved edits that an action would replace (`edits_would_be_lost`), cancellation, timeouts and internal faults. Each variant has a stable code. Commands return `{ code, message }`, which the UI shows as is.

### Logging and redaction

Every log line passes through `Redactor` before it reaches the ring buffer, the rotating log file or the UI. It masks apksigner and keytool passwords, `password=`/`token:` style values, bearer tokens, URL credentials, PEM private keys, common API token formats, and any secret registered at runtime, such as a keystore password.

### Storage and settings

SQLite runs in WAL mode at `<app data>/dexforge.db` with ordered migrations. Settings have three sections (`editor`, `toolchain`, `logging`), updated with JSON merge patches and validated before they are saved. Recent projects live in the `recent_projects` table (migration 3).

## Tool manager

`tools/catalog.rs` lists each tool with its executable names, release jar pattern, whether it ships in Android build-tools, how to read its version, the minimum version, whether it needs Java, and installation guidance.

Search order: the path set in Settings, then `JAVA_HOME` for Java, the managed tools folders (Settings, `DEXFORGE_TOOLS_DIR`, `<app data>/tools`), Android SDK build-tools (Settings, `ANDROID_HOME`, `ANDROID_SDK_ROOT`, the Android Studio default), then `PATH`. Every candidate is executed and its version parsed; the report records each candidate checked and why it was accepted or rejected. No tool path is hardcoded.

`ToolManager::resolve(id)` returns the command to run (`java -jar <jar>`, or `java -cp <jar> <main class>` for jars whose manifest starts something else, or the executable, with `JAVA_HOME` and `PATH` set). JADX's `-all` jar launches the GUI by default, so the catalog names `jadx.cli.JadxCLI` as its main class. Modules use `resolve` instead of finding tools themselves.

## APK projects

`ProjectManager::import` reads the APK with the `zip` crate before copying anything. It rejects files that are not zip archives or have no `AndroidManifest.xml`, and records an `ApkSummary`: each root `classesN.dex` with its size and a header parsed by `apk/dex.rs` (magic and version, endian tag, file size, `class_defs` count), native libraries by ABI, and counts and sizes for assets, resources and other entries. A DEX with a bad header is listed with its error instead of failing the import.

Each project is a folder under `<app data>/projects/<id>/`:

```
project.json      Project metadata, APK summary, parsed manifest, modified files and Java status
<name>.apk        Copy of the imported APK, never modified
decoded/          apktool d output; the editable project that the rebuild uses
java/             JADX output (sources/) and its cache stamp (jadx.json)
```

Decoding is the `project.decode` job. It resolves Apktool through `ToolManager` (detecting the toolchain first if it has never run), runs `apktool d -f -p <app data>/apktool-framework -o decoded.partial <apk>`, streams Apktool's output into the log, turns its phase lines into progress, and only replaces `decoded/` once Apktool succeeds. Starting a decode while one is running returns the running job. Decoding again replaces `decoded/`, so it refuses with `edits_would_be_lost` while saved edits exist under it, until the user confirms. Afterwards `apk/manifest.rs` reads the decoded manifest with quick-xml, `apktool.yml` fills SDK and version values that Apktool moves out of the manifest, `project.json` is rewritten and a `projectUpdated` event is published. A manifest that cannot be parsed is stored as `manifestError` and shown in the UI.

`files.rs` groups the decoded folder as Manifest (`AndroidManifest.xml`, `apktool.yml`), Resources (`res/`), Smali (`smali*/`), Java Sources (`java/sources/`), Assets, Native Libraries (`lib/`), Original (the imported APK and `original/`) and Other for anything else. `read_file` accepts only relative paths that resolve inside the project, returns text up to 2 MB, and reports binary or larger files by kind and size.

`project.json` itself is rewritten atomically, and every metadata change (decode finished, file saved, Java finished) goes through one locked read-modify-write so concurrent jobs cannot drop each other's fields.

## Smali

### One editable source

The editable Smali is Apktool's `decoded/smali*/` folders: `smali/` for `classes.dex`, `smali_classesN/` for `classesN.dex`. That is the tree `apktool b` assembles in Phase 4, so there is exactly one copy of the code to edit, rebuild and track. A separate baksmali workspace would need a second copy, a way to keep the two in sync and a merge step before every rebuild, with no benefit for the MVP.

Baksmali is still used, for the one thing Apktool cannot do: regenerate the Smali of one DEX or all of them straight from the original APK (`baksmali d -o <dir> <apk>/classesN.dex`) without decoding resources again. That throws away Smali edits while keeping manifest and resource edits, and it uses the Baksmali version chosen in the Toolchain Manager rather than the one bundled in Apktool. The `project.disassemble` job runs baksmali once per DEX into `smali.partial/`, checks cancellation between files, and only then swaps the folders in, moving the previous ones aside and restoring them if a rename fails. A failed or cancelled run leaves the existing Smali untouched. It requires a decoded project and refuses with `edits_would_be_lost` while saved edits exist in the folders it would replace, until the user confirms. Decode and disassembly never run at the same time for a project.

### Saving

`project_write_file` (`project/edit.rs`) only writes files that already exist under `decoded/`, outside `decoded/original/`, with a `.smali`, `.xml`, `.yml`, `.yaml` or `.json` extension, that are text, and only up to the 2 MB editor limit. The path must be relative and made of plain components; it is canonicalised and must stay inside the project, and the resolved path is checked against the same rules, so a symlink cannot lead a write to a read-only file. The content is written to a temporary file in the same folder, flushed and renamed over the original. Writes are refused while a decode or disassembly is rewriting the project. Each saved path is added to `modifiedFiles` in `project.json`, the list of files edited since they were last generated; a decode or disassembly clears the entries it regenerates.

### Validation

After a Smali file is saved the frontend calls `project_validate_smali`, which runs `smali a -o <scratch>/check.dex [-a <minSdk>] <file>` on that one file. Smali 3 can exit with 0 even when it reports errors, so a file only counts as valid when no `file[line,col] message` diagnostics were printed and a DEX was written; anything else becomes a diagnostic, with the raw output when nothing could be parsed. Diagnostics become Monaco error markers. This is a syntax and per-file assembly check: references to other classes are not resolved, which is what the full rebuild will do.

### Search

`project_search` walks every `decoded/smali*/` folder (without following symlinks) and returns the first match per line, case sensitive or not, with line, column and a trimmed preview, stopping at 1000 matches and saying so.

## Java view

The `project.java` job runs `jadx --no-res --log-level progress -d java.partial <apk>`, turns JADX's `progress: X of Y` lines into job progress, and moves the output to `java/` only when Java sources were written. JADX exits with a non-zero code when some methods fail to decompile; that run still counts as finished, and the number of failures is recorded and logged. `java/jadx.json` stores the SHA-256 of the APK; asking for the Java view again returns without a job when the stamp matches and `java/sources/` exists, unless the user forces a new run. Java files are never writable: the save rules only allow `decoded/`. Java recompilation is outside the MVP.

## Frontend

- `services/backend.ts` defines a `BackendClient`. Inside Tauri it calls commands; outside Tauri every call fails with an explanation, so the UI never shows invented data.
- `layouts/IdeLayout.tsx` uses `react-resizable-panels`. Sizes and visibility persist in local storage.
- Monaco is bundled locally with its workers and a `dexforge-dark` theme. XML, JSON and YAML use Monaco's languages; Smali uses the Monarch tokenizer in `editors/smaliLanguage.ts`.
- `hooks/useProjectActions.ts` holds the project flows (open, reopen, decode, disassemble, decompile to Java, cancel, open file); `hooks/useEditorActions.ts` holds the editor flows (save, save all, validate, close with a prompt, search, open a search result at its line). The project, tree, recent list, jobs, editor tabs and search state live in the Zustand store. Every failure lands in a dismissible error bar or in the view it belongs to.
- An editor tab keeps the loaded file, the current text, a dirty flag, save and validation state, diagnostics and a reveal target. Monaco models are kept per file path so undo history survives switching tabs, and are disposed when a tab closes. Confirmation prompts (unsaved changes, replacing saved edits) use one in-app dialog driven by the store; the window close request goes through the same unsaved-changes prompt.
- Monaco is bundled from `editor.api` plus the features the editor uses (find and replace, go to line, hover, markers, folding and the usual editing commands), not the full `editor.main`.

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

- The webview runs under a strict CSP, and IPC is limited to the registered commands plus `core:default`, `core:window:allow-close`, `core:window:allow-destroy` (to close the window after the unsaved-changes prompt) and `dialog:allow-open`.
- File writes from the UI are confined to editable text files of the decoded project, as described under Saving.
- Tool probes run without stdin and with a timeout; their output is truncated and redacted before it is stored or shown.
