import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import { vi } from "vitest";

import type { BackendClient } from "../../src/services/backend";
import { BackendProvider } from "../../src/services/BackendContext";
import { useAppStore } from "../../src/stores/appStore";
import type {
  AppEvent,
  AppSettings,
  JobSnapshot,
  Project,
  ToolStatus,
  ToolchainReport,
  TreeGroup,
} from "../../src/types/backend";

export const defaultSettings: AppSettings = {
  editor: { fontFamily: "JetBrains Mono", fontSize: 13, tabSize: 4, wordWrap: false, minimap: true },
  toolchain: {
    javaHome: null,
    androidSdkRoot: null,
    managedToolsDir: null,
    toolPaths: {},
    processTimeoutSecs: 60,
    detectOnStartup: true,
  },
  logging: { level: "info" },
};

export function tool(partial: Partial<ToolStatus> & Pick<ToolStatus, "id" | "name" | "state">): ToolStatus {
  return {
    purpose: `${partial.name} purpose`,
    version: null,
    minVersion: null,
    path: null,
    launcher: null,
    source: null,
    buildToolsVersion: null,
    command: null,
    outputExcerpt: null,
    message: null,
    guidance: `Install ${partial.name}`,
    homepage: "https://example.invalid",
    checked: [],
    alternatives: [],
    ...partial,
  };
}

export function report(tools: ToolStatus[]): ToolchainReport {
  return {
    checkedAt: Date.now(),
    tools,
    managedDirs: ["/tools"],
    sdkRoots: [],
    available: tools.filter((t) => t.state === "available").length,
    missing: tools.filter((t) => t.state === "missing").length,
    problems: tools.filter((t) => t.state === "outdated" || t.state === "broken").length,
  };
}

export function job(partial: Partial<JobSnapshot> = {}): JobSnapshot {
  return {
    id: crypto.randomUUID(),
    kind: "toolchain.detect",
    title: "Detect Android toolchain",
    state: "running",
    progress: 0.4,
    message: "Checking JADX",
    error: null,
    cancellable: true,
    createdAt: Date.now(),
    startedAt: Date.now(),
    finishedAt: null,
    ...partial,
  };
}

export type FakeBackend = BackendClient & { emit(event: AppEvent): void };

export function fakeBackend(overrides: Partial<BackendClient> = {}): FakeBackend {
  const listeners = new Set<(event: AppEvent) => void>();
  const backend = {
    available: true,
    appInfo: vi.fn().mockResolvedValue({
      name: "DEXFORGE",
      version: "0.1.0",
      dataDir: "/data",
      databasePath: "/data/dexforge.db",
      schemaVersion: 2,
      logFile: "/logs/dexforge.log",
      defaultManagedToolsDir: "/data/tools",
      projectsDir: "/data/projects",
      os: "windows",
      arch: "x86_64",
    }),
    getSettings: vi.fn().mockResolvedValue(defaultSettings),
    updateSettings: vi.fn().mockResolvedValue(defaultSettings),
    resetSettings: vi.fn().mockResolvedValue(defaultSettings),
    toolchainReport: vi.fn().mockResolvedValue(null),
    detectToolchain: vi.fn().mockResolvedValue("job-id"),
    setToolPath: vi.fn().mockResolvedValue(defaultSettings),
    listJobs: vi.fn().mockResolvedValue([]),
    cancelJob: vi.fn().mockResolvedValue(true),
    jobHistory: vi.fn().mockResolvedValue([]),
    recentLogs: vi.fn().mockResolvedValue([]),
    clearLogs: vi.fn().mockResolvedValue(undefined),
    writeLog: vi.fn().mockResolvedValue(undefined),
    importApk: vi.fn().mockResolvedValue({ project: project(), decodeJob: "decode-job" }),
    openProject: vi.fn().mockResolvedValue(project()),
    recentProjects: vi.fn().mockResolvedValue([]),
    removeRecentProject: vi.fn().mockResolvedValue(true),
    decodeProject: vi.fn().mockResolvedValue("decode-job"),
    projectTree: vi.fn().mockResolvedValue(projectTree()),
    readProjectFile: vi.fn().mockResolvedValue({
      path: "decoded/AndroidManifest.xml",
      name: "AndroidManifest.xml",
      size: 11,
      kind: "text",
      language: "xml",
      content: "<manifest/>",
      limit: 2097152,
      editable: true,
    }),
    writeProjectFile: vi.fn(async () => project()),
    validateSmali: vi.fn(async (_id: string, path: string) => ({ path, valid: true, diagnostics: [] })),
    searchProject: vi.fn().mockResolvedValue({ query: "", caseSensitive: false, filesSearched: 0, matches: [], truncated: false }),
    disassembleProject: vi.fn().mockResolvedValue("disassemble-job"),
    decompileJava: vi.fn().mockResolvedValue("java-job"),
    onCloseRequested: vi.fn().mockResolvedValue(() => undefined),
    subscribe: vi.fn(async (handler: (event: AppEvent) => void) => {
      listeners.add(handler);
      return () => listeners.delete(handler);
    }),
    pickPath: vi.fn().mockResolvedValue(null),
    closeWindow: vi.fn().mockResolvedValue(undefined),
    emit: (event: AppEvent) => listeners.forEach((listener) => listener(event)),
    ...overrides,
  };
  return backend as FakeBackend;
}

export function resetStore() {
  useAppStore.setState({
    info: null,
    settings: null,
    toolchain: null,
    jobs: {},
    logs: [],
    backendError: null,
    screen: "welcome",
    bottomTab: "logs",
    selectedTool: null,
    panels: { left: true, bottom: true },
    layoutRevision: 0,
    project: null,
    tree: null,
    treeError: null,
    recent: [],
    decodeJobId: null,
    projectError: null,
    tabs: [],
    activeTab: "info",
    disassembleJobId: null,
    javaJobId: null,
    dialog: null,
    search: { query: "", caseSensitive: false, running: false, results: null, error: null },
  });
}

export function renderWithBackend(ui: ReactElement, backend: BackendClient = fakeBackend()) {
  return { backend, ...render(<BackendProvider client={backend}>{ui}</BackendProvider>) };
}

export function project(partial: Partial<Project> = {}): Project {
  return {
    id: "tiny-1a2b3c4d",
    name: "tiny",
    dir: "/data/projects/tiny-1a2b3c4d",
    apkFile: "tiny.apk",
    sourcePath: "/home/user/tiny.apk",
    importedAt: 1,
    apk: {
      fileSize: 4096,
      entryCount: 6,
      dexFiles: [
        { name: "classes.dex", size: 2048, header: { version: "035", fileSize: 2048, classDefs: 12 }, error: null },
        { name: "classes2.dex", size: 10, header: null, error: "missing the DEX magic" },
      ],
      nativeAbis: [{ abi: "arm64-v8a", libraries: [{ name: "libtiny.so", size: 100 }] }],
      assets: { count: 2, totalSize: 300 },
      resources: { count: 3, totalSize: 900 },
      hasResourceTable: true,
      other: { count: 1, totalSize: 10 },
    },
    manifest: {
      packageName: "com.example.tiny",
      versionName: "1.2.3",
      versionCode: "7",
      minSdk: "21",
      targetSdk: "34",
      permissions: ["android.permission.INTERNET", "android.permission.CAMERA"],
    },
    manifestError: null,
    decodedAt: 2,
    modifiedFiles: [],
    java: null,
    ...partial,
  };
}

const file = (path: string, size = 10) => ({ name: path.split("/").pop() ?? path, path, isDir: false, size, children: [] });

export function projectTree(): TreeGroup[] {
  return [
    { id: "manifest", label: "Manifest", nodes: [file("decoded/AndroidManifest.xml"), file("decoded/apktool.yml")] },
    {
      id: "resources",
      label: "Resources",
      nodes: [{ name: "values", path: "decoded/res/values", isDir: true, size: 0, children: [file("decoded/res/values/strings.xml")] }],
    },
    {
      id: "smali",
      label: "Smali",
      nodes: [
        {
          name: "smali",
          path: "decoded/smali",
          isDir: true,
          size: 0,
          children: [
            {
              name: "com",
              path: "decoded/smali/com",
              isDir: true,
              size: 0,
              children: [file("decoded/smali/com/Main.smali"), file("decoded/smali/com/Helper.smali")],
            },
          ],
        },
      ],
    },
    { id: "assets", label: "Assets", nodes: [] },
    { id: "nativeLibraries", label: "Native Libraries", nodes: [] },
    { id: "original", label: "Original", nodes: [file("tiny.apk", 4096)] },
  ];
}
