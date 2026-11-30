export type LogLevel = "trace" | "debug" | "info" | "warn" | "error";

export interface ErrorPayload {
  code: string;
  message: string;
}

export type JobState = "queued" | "running" | "succeeded" | "failed" | "cancelled";

export interface JobSnapshot {
  id: string;
  kind: string;
  title: string;
  state: JobState;
  progress: number | null;
  message: string | null;
  error: ErrorPayload | null;
  cancellable: boolean;
  createdAt: number;
  startedAt: number | null;
  finishedAt: number | null;
}

export interface LogRecord {
  sequence: number;
  timestamp: number;
  level: LogLevel;
  target: string;
  message: string;
}

export type ToolId = "java" | "jadx" | "apktool" | "smali" | "baksmali" | "apksigner" | "zipalign" | "aapt2";
export type ToolState = "available" | "outdated" | "broken" | "missing";
export type ToolSource = "configured" | "javaHome" | "managed" | "androidSdk" | "systemPath";
export type Launcher = "executable" | "javaJar";

export interface CheckedCandidate {
  path: string;
  source: ToolSource;
  launcher: Launcher;
  outcome: string;
}

export interface ToolStatus {
  id: ToolId;
  name: string;
  purpose: string;
  state: ToolState;
  version: string | null;
  minVersion: string | null;
  path: string | null;
  launcher: Launcher | null;
  source: ToolSource | null;
  buildToolsVersion: string | null;
  command: string | null;
  outputExcerpt: string | null;
  message: string | null;
  guidance: string;
  homepage: string;
  checked: CheckedCandidate[];
  alternatives: string[];
}

export interface ToolchainReport {
  checkedAt: number;
  tools: ToolStatus[];
  managedDirs: string[];
  sdkRoots: string[];
  available: number;
  missing: number;
  problems: number;
}

export interface EditorSettings {
  fontFamily: string;
  fontSize: number;
  tabSize: number;
  wordWrap: boolean;
  minimap: boolean;
}

export interface ToolchainSettings {
  javaHome: string | null;
  androidSdkRoot: string | null;
  managedToolsDir: string | null;
  toolPaths: Partial<Record<ToolId, string>>;
  processTimeoutSecs: number;
  detectOnStartup: boolean;
}

export interface AppSettings {
  editor: EditorSettings;
  toolchain: ToolchainSettings;
  logging: { level: LogLevel };
}

export interface AppInfo {
  name: string;
  version: string;
  dataDir: string;
  databasePath: string;
  schemaVersion: number;
  logFile: string | null;
  defaultManagedToolsDir: string;
  os: string;
  arch: string;
}

export type AppEvent =
  | { type: "jobUpdated"; payload: JobSnapshot }
  | { type: "log"; payload: LogRecord }
  | { type: "toolchainUpdated"; payload: ToolchainReport }
  | { type: "settingsChanged"; payload: AppSettings };

export type DeepPartial<T> = {
  [K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> | null : T[K] | null;
};
