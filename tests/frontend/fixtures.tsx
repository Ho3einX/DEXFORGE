import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import { vi } from "vitest";

import type { BackendClient } from "../../src/services/backend";
import { BackendProvider } from "../../src/services/BackendContext";
import { useAppStore } from "../../src/stores/appStore";
import type { AppEvent, AppSettings, JobSnapshot, ToolStatus, ToolchainReport } from "../../src/types/backend";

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
  });
}

export function renderWithBackend(ui: ReactElement, backend: BackendClient = fakeBackend()) {
  return { backend, ...render(<BackendProvider client={backend}>{ui}</BackendProvider>) };
}
