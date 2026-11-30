# DEXFORGE

DEXFORGE is a lightweight desktop workbench for Android APKs: open an APK, inspect it, edit its Smali, read its decompiled Java, then rebuild, align, sign and verify it. It is built with Rust, Tauri 2 and React and targets Windows 10 and 11.

The current goal is a small, solid MVP, defined in [docs/MVP.md](docs/MVP.md). The full long-term vision lives in [docs/SPEC.md](docs/SPEC.md).

> **Status: Phase 3 of the MVP.** Open an APK, decode it with Apktool, inspect it, edit and save its Smali (and its XML resources), validate Smali with the smali assembler, search across all Smali files, and read JADX's Java output. Rebuild, alignment and signing come in the next phase. Those entries are visible but disabled and marked as coming in a later phase; nothing is simulated.

Only work on applications you own or are authorised to test.

## MVP scope

- Open an APK and see its package, version, min and target SDK, permissions, DEX files and a file tree.
- View the decoded manifest and resources (`apktool d`).
- Edit the Smali that Apktool decodes in Monaco with highlighting, tabs, find and replace, and save; regenerate it per DEX with `baksmali`.
- Read JADX Java output (read only).
- Rebuild (`apktool b` / `smali`), `zipalign`, sign with your own keystore through `apksigner`, and verify.
- Toolchain manager, settings and recent projects in SQLite, and a build log panel.

## What works today

- **Open APK.** File > Open APK… (Ctrl+O) copies the APK into its own project folder, reads its zip contents in Rust and starts `apktool d` as a background job with progress, logging and cancellation.
- **Project info.** Package, version name and code, min and target SDK, permissions, native libraries by ABI, and every `classesN.dex` with its size, DEX version and class count read from the header.
- **Explorer.** The decoded project grouped as Manifest, Resources, Smali, Java Sources, Assets, Native Libraries and Original, with a name filter. Files open in Monaco tabs with Smali, XML, YAML, JSON and Java highlighting; binary and very large files are described instead of shown. Saved edits are marked with an M, unsaved ones with a dot.
- **Smali editing.** Smali, XML, YAML and JSON files of the decoded project are editable. Ctrl+S saves (atomically, inside the project only), Ctrl+Shift+S saves all, and closing a tab, the project or the window with unsaved changes asks first. Monaco's find and replace (Ctrl+F, Ctrl+H) and go to line (Ctrl+G) work in every tab.
- **Smali validation.** After each save the file is assembled on its own with `smali a`; errors appear as markers at their line and column. This checks syntax and per-file assembly only, not references to other classes.
- **Search in Smali.** Project > Find in Smali Files (Ctrl+Shift+F) searches every `smali*` folder; results open at their line.
- **Disassemble again.** `baksmali d` regenerates the Smali of one DEX or all of them straight from the original APK without decoding resources again. Saved Smali edits are never replaced without confirmation.
- **Java view.** Project > Decompile to Java runs JADX as a cancellable job. Its output is cached per APK hash and opens read only under Java Sources; Java recompilation is not part of the MVP.
- **Recent projects** on the Welcome screen and under File > Open Recent.

- **Toolchain Manager.** Detects Java, JADX, Apktool, Smali, Baksmali, apksigner, zipalign and AAPT2 from configured paths, `JAVA_HOME`, a managed tools folder, Android SDK build-tools and `PATH`. Each tool is run to check its version; missing, broken or outdated tools come with fix-it guidance, and paths can be overridden per tool.
- **Pinned tool downloads.** `npm run tools:fetch` installs JADX 1.5.7, Apktool 3.0.3, Smali 3.0.10 and Baksmali 3.0.10 and verifies their SHA-256 checksums.
- **Background jobs** with live progress and cancellation, shown in the Tasks tab.
- **Log panel** with secret redaction, a rotating log file and filtering.
- **Settings** stored in SQLite, editable as a form or as `settings.json`.
- **IDE shell.** Menu bar, explorer on the left, editor area in the centre, log, tasks and search at the bottom, all resizable and collapsible with a remembered layout. Shortcuts: Ctrl+O (open APK), Ctrl+S / Ctrl+Shift+S (save / save all), Ctrl+Shift+F (search Smali), Ctrl+B (explorer), Ctrl+J (output), Ctrl+, (settings).

## Quick start (Windows)

Requirements: Visual Studio 2022 C++ Build Tools, WebView2 Runtime, Rust stable (MSVC), Node.js 22, JDK 17+, Android SDK Build-Tools 34+. Full setup: [docs/BUILD_GUIDE.md](docs/BUILD_GUIDE.md).

```powershell
git clone https://github.com/Ho3einX/DEXFORGE.git
cd DEXFORGE
npm ci
npm run tools:fetch
npm run tauri dev
```

Build installers with `npm run tauri build`; the NSIS and MSI bundles land in `src-tauri/target/release/bundle/`.

## Scripts

| Command | Purpose |
| --- | --- |
| `npm run tauri dev` | Run the desktop app with hot reload |
| `npm run tauri build` | Build the release executable and installers |
| `npm run build` | Type-check and build the frontend |
| `npm test` | Run the Vitest component tests |
| `npm run tools:fetch` | Download and verify the pinned JADX, Apktool and Smali jars |
| `npm run lint:comments` | Enforce the no-comment source rule |
| `cargo test -p dexforge-engine` | Run the Rust tests (from `src-tauri`) |

## Repository layout

```
src/                       React frontend
src-tauri/src/             Tauri app: setup, event bridge, commands
src-tauri/crates/          dexforge-engine: Rust core (core, storage, tools, apk, project, smali, java), testable without a webview
scripts/                   Tool fetcher, lock file, comment checker
tests/frontend/            Vitest component tests
docs/                      MVP scope, specification, architecture, build guide
```

## Documentation

- [MVP scope](docs/MVP.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Windows build guide](docs/BUILD_GUIDE.md)
- [Contributing](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)
- [Full specification](docs/SPEC.md) and [plugin design note](docs/PLUGIN_SDK.md)

## Roadmap

1. Architecture, shell, toolchain manager and settings (done)
2. Open APK: project workspace, APK info, file tree, recent projects, decoded manifest and resources (done)
3. Smali editor and the read-only JADX Java view (this release)
4. Rebuild, zipalign, sign and verify

## License

MIT
