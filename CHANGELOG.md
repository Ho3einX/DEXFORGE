# Changelog

All notable changes to DEXFORGE are recorded here. The project follows [Semantic Versioning](https://semver.org/) and the format of [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased]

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
