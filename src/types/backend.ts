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
  projectsDir: string;
  os: string;
  arch: string;
}

export type AppEvent =
  | { type: "jobUpdated"; payload: JobSnapshot }
  | { type: "log"; payload: LogRecord }
  | { type: "toolchainUpdated"; payload: ToolchainReport }
  | { type: "settingsChanged"; payload: AppSettings }
  | { type: "projectUpdated"; payload: Project };

export type DeepPartial<T> = {
  [K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> | null : T[K] | null;
};

export interface DexHeader {
  version: string;
  fileSize: number;
  classDefs: number;
}

export interface DexFile {
  name: string;
  size: number;
  header: DexHeader | null;
  error: string | null;
}

export interface NativeAbi {
  abi: string;
  libraries: { name: string; size: number }[];
}

export interface EntryGroup {
  count: number;
  totalSize: number;
}

export interface ApkSummary {
  fileSize: number;
  entryCount: number;
  dexFiles: DexFile[];
  nativeAbis: NativeAbi[];
  assets: EntryGroup;
  resources: EntryGroup;
  hasResourceTable: boolean;
  other: EntryGroup;
}

export interface ManifestInfo {
  packageName: string | null;
  versionName: string | null;
  versionCode: string | null;
  minSdk: string | null;
  targetSdk: string | null;
  permissions: string[];
}

export interface Project {
  id: string;
  name: string;
  dir: string;
  apkFile: string;
  sourcePath: string;
  importedAt: number;
  apk: ApkSummary;
  manifest: ManifestInfo | null;
  manifestError: string | null;
  decodedAt: number | null;
  modifiedFiles: string[];
  java: JavaInfo | null;
}

export interface JavaInfo {
  decompiledAt: number;
  errors: number;
}

export interface ImportedProject {
  project: Project;
  decodeJob: string;
}

export interface RecentProject {
  id: string;
  name: string;
  packageName: string | null;
  projectDir: string;
  openedAt: number;
  available: boolean;
}

export type TreeGroupId = "manifest" | "resources" | "smali" | "javaSources" | "assets" | "nativeLibraries" | "original" | "other";

export interface FileNode {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  children: FileNode[];
}

export interface TreeGroup {
  id: TreeGroupId;
  label: string;
  nodes: FileNode[];
}

export type FileKind = "text" | "binary" | "tooLarge";

export interface FileContent {
  path: string;
  name: string;
  size: number;
  kind: FileKind;
  language: string;
  content: string | null;
  limit: number;
  editable: boolean;
}

export interface Diagnostic {
  line: number | null;
  column: number | null;
  message: string;
}

export interface SmaliValidation {
  path: string;
  valid: boolean;
  diagnostics: Diagnostic[];
}

export interface SearchMatch {
  path: string;
  line: number;
  column: number;
  preview: string;
}

export interface SearchResults {
  query: string;
  caseSensitive: boolean;
  filesSearched: number;
  matches: SearchMatch[];
  truncated: boolean;
}
