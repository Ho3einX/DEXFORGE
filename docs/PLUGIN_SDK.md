# Plugins (future design note)

Plugins are out of scope for the MVP (see [MVP.md](MVP.md)). This note records the intended direction from [SPEC.md](SPEC.md) section 13 so later work starts from the same assumptions.

- Plugins run as WebAssembly modules on a WASI runtime, never as unrestricted native binaries.
- A plugin is a ZIP with a manifest that declares its id, version, the DEXFORGE API version it targets, its dependencies and the permissions it needs (for example read project files or add a menu command).
- The host checks API compatibility and permissions before loading, and each plugin gets its own log stream and settings.
- Plugins may add analysis passes, editor commands, context menu actions, file format viewers, report generators and extra build steps.

Nothing in the current code loads plugins, and the UI does not offer plugin features.
