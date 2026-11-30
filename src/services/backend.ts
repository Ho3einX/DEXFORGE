import type {
  AppEvent,
  AppInfo,
  AppSettings,
  DeepPartial,
  ErrorPayload,
  FileContent,
  ImportedProject,
  JobSnapshot,
  LogLevel,
  LogRecord,
  Project,
  RecentProject,
  ToolchainReport,
  TreeGroup,
  ToolId,
} from "../types/backend";

export const EVENT_CHANNEL = "dexforge://event";

export interface PickPathOptions {
  directory: boolean;
  title: string;
  defaultPath?: string;
  filters?: { name: string; extensions: string[] }[];
}

export interface BackendClient {
  readonly available: boolean;
  appInfo(): Promise<AppInfo>;
  getSettings(): Promise<AppSettings>;
  updateSettings(patch: DeepPartial<AppSettings> | Record<string, unknown>): Promise<AppSettings>;
  resetSettings(): Promise<AppSettings>;
  toolchainReport(): Promise<ToolchainReport | null>;
  detectToolchain(): Promise<string>;
  setToolPath(tool: ToolId, path: string | null): Promise<AppSettings>;
  listJobs(): Promise<JobSnapshot[]>;
  cancelJob(id: string): Promise<boolean>;
  jobHistory(limit?: number): Promise<JobSnapshot[]>;
  recentLogs(limit?: number): Promise<LogRecord[]>;
  clearLogs(): Promise<void>;
  writeLog(level: LogLevel, message: string): Promise<void>;
  importApk(path: string): Promise<ImportedProject>;
  openProject(id: string): Promise<Project>;
  recentProjects(): Promise<RecentProject[]>;
  removeRecentProject(id: string): Promise<boolean>;
  decodeProject(id: string): Promise<string>;
  projectTree(id: string): Promise<TreeGroup[]>;
  readProjectFile(id: string, path: string): Promise<FileContent>;
  subscribe(handler: (event: AppEvent) => void): Promise<() => void>;
  pickPath(options: PickPathOptions): Promise<string | null>;
  closeWindow(): Promise<void>;
}

export class BackendError extends Error {
  readonly code: string;

  constructor(payload: ErrorPayload) {
    super(payload.message);
    this.name = "BackendError";
    this.code = payload.code;
  }
}

export const BACKEND_UNAVAILABLE_MESSAGE =
  "The DEXFORGE backend is not available. Start the desktop app with `npm run tauri dev`; the plain browser preview has no Rust core.";

function toBackendError(error: unknown): BackendError {
  if (error instanceof BackendError) return error;
  if (error && typeof error === "object" && "code" in error && "message" in error) {
    return new BackendError(error as ErrorPayload);
  }
  return new BackendError({ code: "ipc", message: String(error) });
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

class TauriBackend implements BackendClient {
  readonly available = true;

  private async call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      return await invoke<T>(command, args);
    } catch (error) {
      throw toBackendError(error);
    }
  }

  appInfo() {
    return this.call<AppInfo>("app_info");
  }
  getSettings() {
    return this.call<AppSettings>("settings_get");
  }
  updateSettings(patch: DeepPartial<AppSettings> | Record<string, unknown>) {
    return this.call<AppSettings>("settings_update", { patch });
  }
  resetSettings() {
    return this.call<AppSettings>("settings_reset");
  }
  toolchainReport() {
    return this.call<ToolchainReport | null>("tools_report");
  }
  detectToolchain() {
    return this.call<string>("tools_detect");
  }
  setToolPath(tool: ToolId, path: string | null) {
    return this.call<AppSettings>("tools_set_path", { tool, path });
  }
  listJobs() {
    return this.call<JobSnapshot[]>("jobs_list");
  }
  cancelJob(id: string) {
    return this.call<boolean>("jobs_cancel", { id });
  }
  jobHistory(limit = 100) {
    return this.call<JobSnapshot[]>("jobs_history", { limit });
  }
  recentLogs(limit = 1000) {
    return this.call<LogRecord[]>("logs_recent", { limit });
  }
  clearLogs() {
    return this.call<void>("logs_clear");
  }
  writeLog(level: LogLevel, message: string) {
    return this.call<void>("logs_write", { level, message });
  }
  importApk(path: string) {
    return this.call<ImportedProject>("project_import", { path });
  }
  openProject(id: string) {
    return this.call<Project>("project_open", { id });
  }
  recentProjects() {
    return this.call<RecentProject[]>("project_recent");
  }
  removeRecentProject(id: string) {
    return this.call<boolean>("project_remove_recent", { id });
  }
  decodeProject(id: string) {
    return this.call<string>("project_decode", { id });
  }
  projectTree(id: string) {
    return this.call<TreeGroup[]>("project_tree", { id });
  }
  readProjectFile(id: string, path: string) {
    return this.call<FileContent>("project_read_file", { id, path });
  }
  async subscribe(handler: (event: AppEvent) => void) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<AppEvent>(EVENT_CHANNEL, (event) => handler(event.payload));
  }
  async pickPath(options: PickPathOptions) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selection = await open({
      directory: options.directory,
      multiple: false,
      title: options.title,
      defaultPath: options.defaultPath,
      filters: options.filters,
    });
    return typeof selection === "string" ? selection : null;
  }
  async closeWindow() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  }
}

class UnavailableBackend implements BackendClient {
  readonly available = false;

  private fail<T>(): Promise<T> {
    return Promise.reject(new BackendError({ code: "backend_unavailable", message: BACKEND_UNAVAILABLE_MESSAGE }));
  }

  appInfo() {
    return this.fail<AppInfo>();
  }
  getSettings() {
    return this.fail<AppSettings>();
  }
  updateSettings() {
    return this.fail<AppSettings>();
  }
  resetSettings() {
    return this.fail<AppSettings>();
  }
  toolchainReport() {
    return this.fail<ToolchainReport | null>();
  }
  detectToolchain() {
    return this.fail<string>();
  }
  setToolPath() {
    return this.fail<AppSettings>();
  }
  listJobs() {
    return this.fail<JobSnapshot[]>();
  }
  cancelJob() {
    return this.fail<boolean>();
  }
  jobHistory() {
    return this.fail<JobSnapshot[]>();
  }
  recentLogs() {
    return this.fail<LogRecord[]>();
  }
  clearLogs() {
    return this.fail<void>();
  }
  writeLog() {
    return Promise.resolve();
  }
  importApk() {
    return this.fail<ImportedProject>();
  }
  openProject() {
    return this.fail<Project>();
  }
  recentProjects() {
    return this.fail<RecentProject[]>();
  }
  removeRecentProject() {
    return this.fail<boolean>();
  }
  decodeProject() {
    return this.fail<string>();
  }
  projectTree() {
    return this.fail<TreeGroup[]>();
  }
  readProjectFile() {
    return this.fail<FileContent>();
  }
  subscribe() {
    return Promise.resolve(() => undefined);
  }
  pickPath() {
    return this.fail<string | null>();
  }
  closeWindow() {
    return Promise.resolve();
  }
}

export function createBackend(): BackendClient {
  return isTauriRuntime() ? new TauriBackend() : new UnavailableBackend();
}

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}
