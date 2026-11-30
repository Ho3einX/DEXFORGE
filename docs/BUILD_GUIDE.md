# DEXFORGE Build Guide (Windows 10 and 11)

This guide covers setting up a development machine, running the DEXFORGE MVP, testing it and producing Windows installers. Windows installers must be built on Windows (locally or in CI); they cannot be cross-compiled from Linux or macOS with this setup.

## 1. Prerequisites

| Requirement | Version | Notes |
| --- | --- | --- |
| Windows | 10 (1809+) or 11, x64 | ARM64 works with the matching Rust target |
| Microsoft C++ Build Tools | Visual Studio 2022 Build Tools | Select **Desktop development with C++** (MSVC v143 and a Windows 10/11 SDK) |
| WebView2 Runtime | Evergreen | Preinstalled on Windows 11 and current Windows 10. Otherwise install the Evergreen Bootstrapper from Microsoft |
| Rust | stable, MSVC toolchain | `rustup default stable-x86_64-pc-windows-msvc` |
| Node.js | 20 LTS or newer (22 recommended) | Includes npm |
| JDK | 17 or newer | Needed at runtime by JADX, Apktool, Smali, Baksmali and apksigner |
| Android SDK Build-Tools | 34 or newer | Provides apksigner, zipalign and aapt2 |

Install Rust from https://rustup.rs and accept the MSVC default. Install the JDK (for example Eclipse Temurin 17) and the Android command-line tools or Android Studio, then:

```powershell
sdkmanager "build-tools;36.0.0"
setx JAVA_HOME "C:\Program Files\Eclipse Adoptium\jdk-17"
setx ANDROID_HOME "%LOCALAPPDATA%\Android\Sdk"
```

Open a new terminal so the variables take effect.

## 2. Get the source and dependencies

```powershell
git clone https://github.com/Ho3einX/DEXFORGE.git
cd DEXFORGE
npm ci
npm run tools:fetch
```

`npm run tools:fetch` downloads the pinned JADX, Apktool, Smali and Baksmali releases listed in `scripts/tools.lock.json`, verifies each SHA-256 checksum and installs them in `%APPDATA%\com.dexforge.app\tools`, the folder DEXFORGE searches by default. Use `--dest <folder>` to install elsewhere and point **Settings > Toolchain > Managed tools folder** at it. A checksum mismatch aborts the install.

## 3. Run in development

```powershell
npm run tauri dev
```

This starts Vite on port 1420 and launches the desktop window with hot reload. On first start DEXFORGE detects the toolchain and shows the results in the Toolchain Manager. Data lives in `%APPDATA%\com.dexforge.app` (database, managed tools) and logs in `%LOCALAPPDATA%\com.dexforge.app\logs`.

`npm run dev` alone serves the UI in a browser without the Rust core; the UI says so and does not show any data.

## 4. Test

```powershell
npm run lint:comments
npm test
npm run build
cd src-tauri
cargo test -p dexforge-engine
cargo clippy --workspace --all-targets -- -D warnings
```

Some integration tests create shell scripts to stand in for tools and are compiled only on Unix; on Windows the unit tests still cover version parsing, lookup rules (including `.exe`, `.bat` and `.cmd` resolution), settings, storage, jobs and redaction.

`tests/project_manager.rs` includes a real `apktool d` run. It builds a tiny APK at test time from `tests/fixtures/tiny-apk` with `javac`, `d8` and `aapt2`, so it needs `JAVA_HOME`, `ANDROID_HOME` (build-tools and one platform) and Apktool, for example `npm run tools:fetch` plus `DEXFORGE_TOOLS_DIR` pointing at the fetched tools. When any of these is missing the test prints `SKIPPED ...` with the reason and passes. No APK binaries are committed.

## 5. Build installers

```powershell
npm run tauri build
```

The release build runs `npm run build`, compiles the Rust workspace with LTO and produces:

- `src-tauri\target\release\dexforge.exe`
- `src-tauri\target\release\bundle\nsis\DEXFORGE_0.1.0_x64-setup.exe`
- `src-tauri\target\release\bundle\msi\DEXFORGE_0.1.0_x64_en-US.msi`

The NSIS installer installs per user and downloads the WebView2 bootstrapper if the runtime is missing. Building the MSI needs the WiX Toolset, which the Tauri CLI downloads automatically on first use.

### Code signing

Unsigned installers trigger SmartScreen warnings. To sign, set `bundle.windows.certificateThumbprint`, `digestAlgorithm` and `timestampUrl` in `src-tauri/tauri.conf.json` for a certificate in the Windows certificate store, or configure `signCommand`. Never commit certificates or passwords to the repository.

## 6. Continuous integration

`.github/workflows/windows-build.yml` runs on `windows-latest`: it installs Node and Rust, runs the frontend tests and build, runs the engine tests and clippy, then runs `npm run tauri build` and uploads the NSIS and MSI bundles as artifacts.

## 7. Troubleshooting

| Symptom | Fix |
| --- | --- |
| `link.exe not found` | Install the C++ Build Tools workload and restart the terminal |
| Blank window on start | Install or repair the WebView2 Runtime |
| Java reported missing | Set `JAVA_HOME` or Settings > Toolchain > Java home, then Re-detect |
| apksigner broken | It is a `.bat` launcher that needs Java; select it in the Toolchain Manager to see the probe output |
| Tool reported outdated | Install the version listed as minimum, or run `npm run tools:fetch` |
