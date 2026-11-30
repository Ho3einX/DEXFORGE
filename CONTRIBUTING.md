# Contributing to DEXFORGE

Thank you for helping build DEXFORGE. The current target is the MVP in [docs/MVP.md](docs/MVP.md); keep changes inside that scope, keep them small, and prefer plain modules and functions over new abstraction layers. This guide covers the workflow, the code rules and the checks every change must pass.

## Workflow

1. Work on a feature branch and keep each change focused on one subsystem.
2. Run the full check list below before opening a pull request.
3. Use [Conventional Commits](https://www.conventionalcommits.org/) for messages, for example `feat: implement APK project manager`, `fix: resolve DEX compilation issues`, `perf: optimize large APK processing`.
4. Update `CHANGELOG.md`, and `README.md` when setup or features change.
5. Never force push shared branches and never rewrite published history.

## Code rules

- Build real functionality. No mock results, no simulated success, no placeholder buttons that pretend to work. Unfinished features stay disabled and say they are coming in a later phase.
- Do not hardcode external tool paths. Every tool goes through the tool manager.
- Keep the UI decoupled from the core: the frontend talks to Tauri commands and events only.
- Errors are structured (`CoreError` with a stable `code`) and are surfaced to the user, never swallowed.
- Secrets never reach logs. Log through `tracing` so the redactor sees every line, and register runtime secrets such as keystore passwords with the redactor.
- **No `#` comments anywhere in source or configuration files** (Rust, TypeScript, TOML, YAML, JSON, scripts). `#` is allowed only where syntax needs it, such as Rust attributes, CSS colours, shebang lines and Markdown headings. Avoid comments in general; prefer clear names and small functions. `npm run lint:comments` enforces this.

## Checks

```bash
npm run lint:comments
npm test
npm run build
cd src-tauri
cargo fmt --all -- --check
cargo clippy -p dexforge-engine --all-targets -- -D warnings
cargo test -p dexforge-engine
cargo clippy -p dexforge -- -D warnings
```

## Security

- Never commit keystores, private keys, certificates, passwords, APKs or build outputs. `.gitignore` blocks the common file types; check `git status` before every commit.
- Only analyse applications you are authorised to analyse.
