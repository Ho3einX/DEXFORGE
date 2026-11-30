import { create } from "zustand";

import type { AppInfo, AppSettings, JobSnapshot, LogRecord, ToolchainReport, ToolId } from "../types/backend";

export type ScreenId = "welcome" | "toolchain" | "settings";
export type BottomTab = "tasks" | "logs";

export const MAX_LOG_RECORDS = 5000;

export interface PanelVisibility {
  left: boolean;
  bottom: boolean;
}

const PANEL_STORAGE_KEY = "dexforge.panels.visibility";

function loadPanelVisibility(): PanelVisibility {
  const fallback = { left: true, bottom: true };
  try {
    const raw = globalThis.localStorage?.getItem(PANEL_STORAGE_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Partial<PanelVisibility>;
    return {
      left: parsed.left ?? true,
      bottom: parsed.bottom ?? true,
    };
  } catch {
    return fallback;
  }
}

function savePanelVisibility(visibility: PanelVisibility) {
  try {
    globalThis.localStorage?.setItem(PANEL_STORAGE_KEY, JSON.stringify(visibility));
  } catch {
    return;
  }
}

export interface AppStore {
  info: AppInfo | null;
  settings: AppSettings | null;
  toolchain: ToolchainReport | null;
  jobs: Record<string, JobSnapshot>;
  logs: LogRecord[];
  backendError: string | null;
  screen: ScreenId;
  bottomTab: BottomTab;
  selectedTool: ToolId | null;
  panels: PanelVisibility;
  layoutRevision: number;
  setInfo(info: AppInfo): void;
  setSettings(settings: AppSettings): void;
  setToolchain(report: ToolchainReport | null): void;
  upsertJob(job: JobSnapshot): void;
  setJobs(jobs: JobSnapshot[]): void;
  appendLog(record: LogRecord): void;
  setLogs(records: LogRecord[]): void;
  clearLogs(): void;
  setBackendError(message: string | null): void;
  openScreen(screen: ScreenId): void;
  setBottomTab(tab: BottomTab): void;
  selectTool(tool: ToolId | null): void;
  setPanelVisible(panel: keyof PanelVisibility, visible: boolean): void;
  togglePanel(panel: keyof PanelVisibility): void;
  resetLayout(): void;
}

export const useAppStore = create<AppStore>((set, get) => ({
  info: null,
  settings: null,
  toolchain: null,
  jobs: {},
  logs: [],
  backendError: null,
  screen: "welcome",
  bottomTab: "logs",
  selectedTool: null,
  panels: loadPanelVisibility(),
  layoutRevision: 0,
  setInfo: (info) => set({ info }),
  setSettings: (settings) => set({ settings }),
  setToolchain: (toolchain) => set({ toolchain }),
  upsertJob: (job) => set((state) => ({ jobs: { ...state.jobs, [job.id]: job } })),
  setJobs: (jobs) =>
    set((state) => {
      const next = { ...state.jobs };
      for (const job of jobs) next[job.id] = job;
      return { jobs: next };
    }),
  appendLog: (record) =>
    set((state) => {
      const last = state.logs[state.logs.length - 1];
      if (last && record.sequence <= last.sequence) return state;
      const logs = state.logs.length >= MAX_LOG_RECORDS ? state.logs.slice(1) : state.logs.slice();
      logs.push(record);
      return { logs };
    }),
  setLogs: (records) => set({ logs: records.slice(-MAX_LOG_RECORDS) }),
  clearLogs: () => set({ logs: [] }),
  setBackendError: (backendError) => set({ backendError }),
  openScreen: (screen) => set({ screen }),
  setBottomTab: (bottomTab) => set({ bottomTab }),
  selectTool: (selectedTool) => set({ selectedTool }),
  setPanelVisible: (panel, visible) => {
    const panels = { ...get().panels, [panel]: visible };
    savePanelVisibility(panels);
    set({ panels });
  },
  togglePanel: (panel) => get().setPanelVisible(panel, !get().panels[panel]),
  resetLayout: () => {
    const panels = { left: true, bottom: true };
    savePanelVisibility(panels);
    set((state) => ({ panels, layoutRevision: state.layoutRevision + 1 }));
  },
}));

export function sortedJobs(jobs: Record<string, JobSnapshot>): JobSnapshot[] {
  return Object.values(jobs).sort((a, b) => b.createdAt - a.createdAt);
}

export function isJobActive(job: JobSnapshot): boolean {
  return job.state === "queued" || job.state === "running";
}
