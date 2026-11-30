DEXFORGE — Advanced Android Reverse Engineering IDE

Project Overview

Build a professional, production-oriented Windows desktop application named DEXFORGE.

DEXFORGE is an advanced Android reverse engineering and APK modification environment designed for developers, security researchers, and reverse engineers.

The application must provide a unified workspace for analyzing, decompiling, editing, rebuilding, signing, and inspecting Android applications.

The primary objective is to create an integrated Android reverse engineering IDE with reliable Java and Smali editing capabilities, rather than simply creating a graphical wrapper around existing command-line tools.

The application must be functional, modular, extensible, and architected for long-term development.

Do not create a static UI prototype. Implement real functionality and connect every major interface component to its corresponding backend operation.

---

1. Technology Stack

Use the following technology stack:

Backend

- Rust as the primary application core.
- Tauri 2 for desktop application integration.
- Tokio for asynchronous operations.
- Serde for serialization.
- SQLite for project metadata and application settings.
- A modular Rust architecture with independent engines.

Frontend

- React
- TypeScript
- Vite
- Tailwind CSS
- Monaco Editor for source code editing.
- Lucide icons.
- Cytoscape.js for interactive code graphs.

Android Reverse Engineering Tools

Integrate the following tools through independent adapters:

- JADX: Java decompilation.
- Smali / Baksmali: DEX disassembly and assembly.
- Android D8: Java bytecode to DEX compilation.
- Android SDK Build Tools: APK packaging.
- Apktool: Android resources and manifest processing.
- apksigner: APK signing and signature verification.
- zipalign: APK alignment.

Use stable and compatible tool versions.

All external tools must be managed through a centralized tool manager.

The application must detect missing dependencies, verify their versions, and provide installation or configuration guidance.

Do not hardcode executable paths.

---

2. Core Application Architecture

Design the backend as independent modules.

Recommended structure:

- application_core
- project_manager
- apk_engine
- dex_engine
- smali_engine
- java_engine
- compilation_engine
- build_engine
- signing_engine
- resource_engine
- manifest_engine
- analysis_engine
- diff_engine
- plugin_engine
- tool_manager
- settings_manager
- logging_engine

Each engine must expose a well-defined interface.

The application must support asynchronous operations, background jobs, cancellation, progress reporting, and structured error handling.

Long-running operations must never freeze the interface.

Use a centralized event system for communication between the Rust backend and React frontend.

---

3. APK Project Manager

Implement a complete project management system.

Features:

- Open APK files.
- Open multiple APK projects simultaneously.
- Import APK files.
- Support standard APK archives.
- Support XAPK and split APK packages where practical.
- Extract APK contents.
- Detect package name.
- Detect application version.
- Detect minimum and target Android SDK versions.
- Detect application permissions.
- Detect available DEX files.
- Detect native libraries.
- Detect Android resources.
- Display the AndroidManifest.xml.
- Save extracted projects in a structured workspace.
- Save project metadata.
- Reopen previous projects.
- Create project backups.
- Export modified APK files.

The project explorer must display a hierarchical file tree.

Organize files into logical groups:

- Java Sources
- Smali Sources
- Resources
- Assets
- Manifest
- Native Libraries
- Original Files
- Build Outputs

Support searching, filtering, and opening files directly from the project explorer.

---

4. Advanced Smali Editor

Implement a professional Smali editing environment.

Features:

- Syntax highlighting.
- Line numbering.
- Code folding.
- Automatic indentation.
- Find and replace.
- Multi-tab editing.
- Go to line.
- Go to definition.
- Search across all Smali files.
- Method navigation.
- Class navigation.
- Register inspection.
- Method signature inspection.
- Parameter visualization.
- Syntax validation.
- Error diagnostics.
- Save and restore editing sessions.

Implement intelligent code navigation.

Allow users to inspect:

- Classes.
- Methods.
- Fields.
- Registers.
- Method invocations.
- Class references.
- String constants.
- Type descriptors.

Provide a Smali assembler that can rebuild modified Smali files into valid DEX files.

Preserve unmodified DEX content whenever possible.

---

5. Java Decompiler and Editor

Integrate JADX as the primary Java decompilation engine.

The Java workspace must provide:

- Java source generation from DEX files.
- Class hierarchy navigation.
- Package exploration.
- Method navigation.
- Syntax highlighting.
- Code completion.
- Import management.
- Find references.
- Rename support.
- Multi-tab editing.
- Error diagnostics.
- Java source formatting.
- Search across all decompiled sources.

Users must be able to edit generated Java source files directly.

Java Recompilation

Implement a complete Java recompilation workflow.

When a user modifies Java source code:

1. Detect modified source files.
2. Resolve Java dependencies.
3. Configure the Android API classpath.
4. Compile modified Java sources.
5. Generate JVM class files.
6. Convert class files into DEX using D8.
7. Validate generated DEX files.
8. Replace corresponding modified classes in the project.
9. Preserve unmodified classes.
10. Report compilation errors with file and line information.

Do not assume that every decompiled Java file is guaranteed to compile.

Handle decompiler-generated constructs, synthetic methods, unsupported language constructs, missing dependencies, and ambiguous source mappings gracefully.

Provide meaningful diagnostics instead of silently ignoring compilation failures.

---

6. Java / Smali Hybrid Editing Engine

This is one of the most important features of DEXFORGE.

Build a dedicated synchronization and mapping subsystem.

Requirements:

- Map Java classes to DEX classes.
- Map Java methods to DEX methods.
- Map Java source locations to Smali methods where possible.
- Display the corresponding Smali method while editing Java.
- Detect modified Java files.
- Detect modified Smali files.
- Compare generated and original DEX structures.
- Identify conflicting modifications.
- Show a structured change report.
- Allow users to inspect generated Smali before rebuilding.

Implement two independent editing workflows.

Workflow A: Java Round Trip

Original DEX → Java Decompilation → Java Editing → Java Compilation → D8 → New DEX.

Workflow B: Smali Round Trip

Original DEX → Smali Disassembly → Smali Editing → Smali Assembly → New DEX.

Hybrid Workflow

Allow users to switch between Java and Smali representations of the same class.

The application must identify the active source representation and detect conflicting changes.

Do not claim byte-for-byte identical output after decompilation and recompilation.

The actual requirement is semantic and structural correctness, with preservation of original DEX content for unchanged classes.

Keep original DEX data and mapping metadata available throughout the project lifecycle.

---

7. DEX Analysis Engine

Implement a dedicated DEX analysis subsystem.

Features:

- DEX file parsing.
- Class extraction.
- Method extraction.
- Field extraction.
- String extraction.
- Type reference analysis.
- Method reference analysis.
- Class reference analysis.
- DEX version detection.
- Multi-DEX support.
- DEX integrity validation.
- DEX structure visualization.

Provide an interactive DEX browser.

Users must be able to inspect the internal structure of a DEX file without manually reading binary data.

Design the architecture so that a custom Rust-based DEX parser can replace external parsing dependencies in the future.

---

8. APK Build System

Create a complete APK build pipeline.

The build engine must support:

- Rebuilding modified projects.
- Processing Android resources.
- Rebuilding AndroidManifest.xml.
- Rebuilding DEX files.
- Preserving native libraries.
- Preserving unmodified assets.
- Supporting multiple DEX files.
- Packaging the final APK.
- Build validation.
- Build logs.
- Build history.
- Build profiles.
- Build cancellation.

Provide three build modes:

Debug Build

For rapid testing and development.

Standard Build

For normal APK rebuilding.

Advanced Build

For configurable compilation, resource processing, DEX generation, and signing options.

Implement automatic error detection.

If a build fails, identify the responsible stage and provide actionable diagnostic information.

---

9. APK Signing Manager

Implement a dedicated signing interface.

Features:

- Create new Java Keystores.
- Import existing Keystores.
- Manage signing certificates.
- Configure key aliases.
- Configure signing options.
- Sign rebuilt APKs.
- Verify APK signatures.
- Display certificate information.
- Display signature scheme support.
- Manage signing profiles.

Support APK Signature Schemes:

- V1
- V2
- V3
- V4 where supported by the Android Build Tools version.

Sensitive signing credentials must not be stored in plaintext.

Use secure credential storage provided by the operating system where possible.

Never expose private keys or passwords in logs.

The application must clearly explain that modifying an APK invalidates its original signature and that signing with a different certificate may prevent updating an already-installed application.

---

10. Resource and Manifest Editor

Implement a visual Android resource management environment.

Support:

- XML editing.
- Manifest editing.
- Resource browsing.
- Drawable inspection.
- Layout inspection.
- String resource editing.
- Color resource editing.
- Dimension resource editing.
- Resource reference navigation.
- Resource ID validation.

Provide XML syntax highlighting and validation.

Detect missing resource references and common resource compilation errors.

Preserve resource consistency during rebuild operations.

---

11. Advanced Code Intelligence

Implement a unified code intelligence subsystem.

Features:

Class Hierarchy

Display inheritance relationships.

Call Graph

Display method invocation relationships.

Cross References

Find all references to a class, method, or field.

String Analyzer

Search and classify application strings.

Dependency Graph

Visualize relationships between application components.

DEX Diff

Compare two DEX files structurally.

APK Diff

Compare two APK versions.

Change Tracking

Display all modifications made during the current project session.

Use interactive graph visualization.

Selecting a node must open the corresponding source file and navigate to the relevant class or method.

---

12. Security Analysis Module

Implement a static application security analysis subsystem.

Include checks for:

- Hardcoded API keys and credentials.
- Sensitive strings.
- Insecure cryptographic configurations.
- Weak hashing algorithms.
- Insecure network configurations.
- Exported Android components.
- Risky application permissions.
- Debuggable application configurations.
- Cleartext traffic configurations.
- Insecure WebView configurations.
- Potentially unsafe file operations.

Provide:

- Finding severity.
- File location.
- Line number when available.
- Technical explanation.
- Evidence.
- Suggested remediation.
- Exportable reports.

All findings must be clearly distinguished from confirmed vulnerabilities.

Do not automatically modify application code during security analysis.

---

13. Plugin Architecture

Build a fully modular plugin system.

Plugins must be able to extend application functionality without requiring modifications to the main application core.

Support:

- ZIP-based plugin installation.
- Plugin manifest validation.
- Plugin versioning.
- Plugin dependency management.
- Plugin enable and disable controls.
- Plugin removal.
- Plugin updates.
- Plugin permissions.
- Plugin configuration.
- Plugin logs.
- Plugin API compatibility checks.

Use WebAssembly/WASI as the preferred isolated plugin runtime.

Define a documented Plugin SDK.

Plugins should be able to register:

- New analysis modules.
- Custom code transformations.
- File format analyzers.
- Custom editor commands.
- Context menu actions.
- Project inspection tools.
- Custom report generators.
- Additional build steps.

Provide a built-in Plugin Manager interface.

Include a sample plugin demonstrating the complete plugin development workflow.

Do not execute arbitrary third-party native binaries with unrestricted access.

---

14. AI Reverse Engineering Assistant

Design an optional AI integration layer.

Features:

- Explain Java methods.
- Explain Smali instructions.
- Summarize complex classes.
- Identify potential suspicious code.
- Explain method relationships.
- Generate documentation.
- Assist with understanding obfuscated code.
- Compare two implementations.
- Explain compilation errors.

AI functionality must be optional.

Support configurable API providers.

Do not upload application source code to external AI providers without explicit user consent.

---

15. User Interface and Design System

The visual design is extremely important.

Create a professional, minimal, modern desktop IDE.

The interface must feel like a combination of a high-quality developer IDE and a specialized reverse engineering workstation.

Color Palette

Use a restrained palette:

- Primary background: #0B1120
- Secondary background: #111827
- Panel background: #172033
- Primary blue: #2563EB
- Bright blue accent: #3B82F6
- Primary text: #F8FAFC
- Secondary text: #94A3B8
- Border: #263449
- Success: #22C55E
- Warning: #F59E0B
- Error: #EF4444

Blue and white must be the primary visual identity.

Prefer dark mode by default.

Avoid excessive gradients, neon effects, glowing borders, unnecessary animations, and decorative elements.

UI Philosophy

- Minimal.
- Professional.
- Clean.
- Compact.
- Consistent.
- Developer-focused.
- Excellent typography.
- Clear visual hierarchy.
- Efficient use of screen space.

Avoid oversized cards and excessive dashboard widgets.

Do not make the application look like a generic SaaS dashboard.

It must look like a serious desktop development tool.

Main Application Layout

Use a professional IDE layout:

Top Navigation

- Application logo.
- Project name.
- File.
- Edit.
- View.
- Project.
- Build.
- Tools.
- Plugins.
- Settings.

Left Sidebar

- Project Explorer.
- Class Browser.
- Resources.
- Search.
- Plugin Explorer.

Main Workspace

- Multi-tab editor.
- Java editor.
- Smali editor.
- XML editor.
- DEX inspector.
- Diff viewer.

Right Sidebar

- Class information.
- Method information.
- Register information.
- Cross references.
- Analysis results.

Bottom Panel

- Build output.
- Terminal.
- Diagnostics.
- Application logs.
- Task progress.

All panels should be resizable and optionally collapsible.

Support workspace layout persistence.

---

16. Required Screens

Implement the following screens:

1. Welcome Screen
2. Project Dashboard
3. APK Import Screen
4. Project Explorer
5. Java Editor
6. Smali Editor
7. Hybrid Editor
8. DEX Inspector
9. Manifest Editor
10. Resource Browser
11. Build Manager
12. APK Signing Manager
13. DEX Diff Viewer
14. APK Diff Viewer
15. Call Graph Viewer
16. Security Analyzer
17. Plugin Manager
18. Application Settings
19. Toolchain Manager
20. Build History

Every screen must be functional and connected to the application architecture.

---

17. Performance and Reliability

The application must handle large APK projects efficiently.

Requirements:

- Asynchronous file processing.
- Background decompilation.
- Incremental compilation.
- Incremental rebuilds.
- Cancellable tasks.
- Memory-efficient parsing.
- Large file handling.
- Persistent project metadata.
- Crash recovery.
- Automatic session restoration.
- Detailed diagnostic logging.

Use caching where appropriate.

Avoid unnecessary re-decompilation of unchanged classes.

Implement structured error handling across all engines.

The frontend must remain responsive during heavy operations.

---

18. Testing and Validation

Create a comprehensive automated testing system.

Include:

- Rust unit tests.
- Integration tests.
- Frontend component tests.
- DEX parsing tests.
- Smali assembly tests.
- Java compilation tests.
- APK rebuild tests.
- APK signing verification tests.
- Plugin loading tests.
- Large project performance tests.

Create synthetic Android test applications with:

- Multiple Java classes.
- Nested classes.
- Interfaces.
- Inheritance.
- Lambda expressions.
- Exception handlers.
- Multiple DEX files.
- Native libraries.
- Android resources.
- Various method signatures.

Test the following workflows:

1. Import an APK.
2. Decompile it into Java.
3. Disassemble its DEX files into Smali.
4. Modify a Java class.
5. Recompile the modified Java.
6. Verify the generated DEX.
7. Modify a Smali method.
8. Assemble the modified Smali.
9. Rebuild the APK.
10. Align the APK.
11. Sign the APK.
12. Verify the signature.
13. Install the APK on an authorized emulator.
14. Verify that the application launches correctly.

Include regression tests to ensure that unmodified classes and resources are preserved.

---

19. Development Requirements

Follow these rules strictly:

- Build a real application, not a visual mockup.
- Do not use fake functionality.
- Do not use placeholder buttons for core features.
- Do not simulate successful compilation.
- Do not return hardcoded analysis results.
- Do not hide backend failures.
- Do not silently skip unsupported files.
- Do not hardcode external tool paths.
- Do not tightly couple the UI to individual engines.
- Keep the code modular and maintainable.
- Use clear naming conventions.
- Add meaningful error messages.
- Include documentation for each major subsystem.

IMPORTANT SOURCE CODE FORMATTING RULE:

Never use hashtags ("#") as comments, section markers, or decorative annotations anywhere in the source code.

Do not insert hashtag-based comments into Rust, TypeScript, TSX, Java, Smali, JSON, configuration files, or any other source files.

Avoid unnecessary comments entirely.

Write clean, professional source code with meaningful identifiers and well-structured modules.

Do not generate decorative comment banners, excessive inline comments, or artificial section separators.

This restriction concerns source code comments and annotations, not legitimate syntax where a language or file format requires the "#" character.

---

20. Project Structure and Documentation

Create a clean and scalable repository.

Suggested structure:

DEXFORGE/

- src-tauri/
  - src/
    - core/
    - engines/
    - adapters/
    - plugins/
    - services/
    - storage/
    - commands/
  - Cargo.toml
- src/
  - components/
  - layouts/
  - pages/
  - editors/
  - panels/
  - hooks/
  - services/
  - stores/
  - types/
  - styles/
- plugins/
- tools/
- tests/
- docs/
- scripts/
- README.md

Create:

- README.md
- ARCHITECTURE.md
- BUILD_GUIDE.md
- PLUGIN_SDK.md
- CONTRIBUTING.md

Document installation, development, building, testing, and packaging for Windows.

---

21. Final Delivery Requirements

The finished application must:

- Run natively on Windows 10 and Windows 11.
- Have a professional dark minimal interface.
- Use blue and white as its primary identity.
- Use Rust for the core application logic.
- Support Java and Smali editing.
- Support DEX rebuilding.
- Support APK rebuilding.
- Support APK signing.
- Support plugin installation.
- Support project persistence.
- Provide detailed diagnostics.
- Be modular and extensible.
- Include automated tests.
- Include complete build instructions.

Prioritize correctness of the Java/Smali editing and rebuilding pipeline over adding superficial features.

Do not claim that Java and Smali conversion is perfectly reversible.

Preserve original DEX data and only replace modified classes when possible.

Implement features incrementally, ensuring each subsystem works before integrating the next.

Start by designing the architecture, initializing the repository, implementing the application shell, and establishing the toolchain management system.

Then implement the complete APK import, DEX inspection, Smali editing, Java decompilation, recompilation, build, and signing workflows.

The final result should feel like a serious commercial-grade Android reverse engineering IDE, not a simple APK editor.

---

22. GitHub Integration and Phase-Based Publishing

GitHub integration is a mandatory part of the development workflow.

After successfully completing each development phase:

1. Run all relevant tests.
2. Verify that the application builds successfully.
3. Review all modified and newly created files.
4. Check for accidental secrets, API keys, passwords, private certificates, and sensitive files.
5. Update project documentation when necessary.
6. Update the CHANGELOG.md file with the completed changes.
7. Update the README.md if new functionality or setup requirements have been introduced.
8. Create a meaningful Git commit describing the completed phase.
9. Push the commit to the configured GitHub repository.

Git Workflow

Use clear and consistent commit messages.

Examples:

- feat: initialize DEXFORGE application architecture
- feat: implement APK project manager
- feat: add Smali editor and assembler
- feat: integrate JADX Java decompiler
- feat: implement Java recompilation pipeline
- feat: add Java and Smali mapping engine
- feat: implement APK build and signing
- feat: introduce plugin management system
- fix: resolve DEX compilation issues
- perf: optimize large APK processing

Important Rules

- Never push unfinished or broken implementations as completed features.
- Never commit generated binaries, temporary files, build artifacts, or local development credentials unless explicitly required.
- Maintain a proper .gitignore.
- Never commit Keystores, private signing keys, passwords, or sensitive certificates.
- Never overwrite existing Git history with force pushes.
- Never delete or modify unrelated existing repository files.
- Preserve existing branches and project history.
- Do not create a new repository if a configured repository already exists.

GitHub Authentication

Use the existing authenticated GitHub integration or configured Git credentials.

Before pushing, verify that the authenticated account has write access to the target repository.

If authentication is unavailable or permissions are insufficient:

- Do not pretend the push succeeded.
- Do not silently skip publishing.
- Explain the exact permission or authentication issue.
- Request the necessary authorization.
- Retry the push after access is restored.

Phase Completion Report

After each phase, provide a short report containing:

- Completed features.
- Important files created or modified.
- Tests executed and their results.
- Known issues.
- Git commit hash.
- GitHub push status.

Final Requirement

Continue development phase by phase.

Every successfully completed phase must be committed and pushed to the configured GitHub repository before starting the next phase.

Keep the remote repository synchronized with the latest stable development state.
