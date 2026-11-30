# DEXFORGE

DEXFORGE is a lightweight desktop workbench for Android APKs: open an APK, inspect it, edit its Smali, read its decompiled Java, then rebuild, align, sign and verify it. It is built with Rust, Tauri 2 and React and targets Windows 10 and 11.

The current goal is a small, solid MVP, defined in [docs/MVP.md](docs/MVP.md). The full long-term vision lives in [docs/SPEC.md](docs/SPEC.md).

> **Status: Phase 2 of the MVP.** The application shell, toolchain manager, settings, log panel and the APK project manager work today: open an APK, decode it with Apktool, inspect its manifest and DEX files, and browse its files read only. Smali editing, the Java view and rebuild/sign come in the next phases. Those entries are visible but disabled and marked as coming in a later phase; nothing is simulated.

Only work on applications you own or are authorised to test.

## MVP scope

- Open an APK and see its package, version, min and target SDK, permissions, DEX files and a file tree.
- View the decoded manifest and resources (`apktool d`).
- Disassemble DEX to Smali (`baksmali`) and edit it in Monaco with highlighting, tabs, find and save.
- Read JADX Java output (read only).
- Rebuild (`apktool b` / `smali`), `zipalign`, sign with your own keystore through `apksigner`, and verify.
- Toolchain manager, settings and recent projects in SQLite, and a build log panel.

## What works today

- **Open APK.** File > Open APK… (Ctrl+O) copies the APK into its own project folder, reads its zip contents in Rust and starts `apktool d` as a background job with progress, logging and cancellation.
- **Project info.** Package, version name and code, min and target SDK, permissions, native libraries by ABI, and every `classesN.dex` with its size, DEX version and class count read from the header.
- **Explorer.** The decoded project grouped as Manifest, Resources, Smali, Assets, Native Libraries and Original, with a name filter. Files open read only in Monaco tabs with XML and Smali highlighting; binary and very large files are described instead of shown.
- **Recent projects** on the Welcome screen and under File > Open Recent.

- **Toolchain Manager.** Detects Java, JADX, Apktool, Smali, Baksmali, apksigner, zipalign and AAPT2 from configured paths, `JAVA_HOME`, a managed tools folder, Android SDK build-tools and `PATH`. Each tool is run to check its version; missing, broken or outdated tools come with fix-it guidance, and paths can be overridden per tool.
- **Pinned tool downloads.** `npm run tools:fetch` installs JADX 1.5.7, Apktool 3.0.3, Smali 3.0.10 and Baksmali 3.0.10 and verifies their SHA-256 checksums.
- **Background jobs** with live progress and cancellation, shown in the Tasks tab.
- **Log panel** with secret redaction, a rotating log file and filtering.
- **Settings** stored in SQLite, editable as a form or as `settings.json`.
- **IDE shell.** Menu bar, explorer on the left, editor area in the centre, log and tasks at the bottom, all resizable and collapsible with a remembered layout. Shortcuts: Ctrl+O (open APK), Ctrl+B (explorer), Ctrl+J (output), Ctrl+, (settings).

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
src-tauri/crates/          dexforge-engine: Rust core (core, storage, tools, apk, project), testable without a webview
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
2. Open APK: project workspace, APK info, file tree, recent projects, decoded manifest and resources (this release)
3. Smali: baksmali disassembly and the Smali editor
4. Java view: JADX output, read only
5. Rebuild, zipalign, sign and verify

## License

MIT
