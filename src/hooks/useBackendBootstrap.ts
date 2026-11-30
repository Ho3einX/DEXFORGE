import { useEffect } from "react";

import { errorMessage } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { useAppStore } from "../stores/appStore";
import type { AppEvent } from "../types/backend";
import { refreshRecent, refreshTree } from "./useProjectActions";

export function useBackendBootstrap() {
  const backend = useBackend();

  useEffect(() => {
    const store = useAppStore.getState;
    if (!backend.available) {
      store().setBackendError(
        "Running without the Rust core. Toolchain detection, settings and logs need the desktop app (npm run tauri dev).",
      );
      return;
    }

    let disposed = false;
    let unsubscribe: (() => void) | null = null;

    const handle = (event: AppEvent) => {
      switch (event.type) {
        case "jobUpdated":
          store().upsertJob(event.payload);
          break;
        case "log":
          store().appendLog(event.payload);
          break;
        case "toolchainUpdated":
          store().setToolchain(event.payload);
          break;
        case "settingsChanged":
          store().setSettings(event.payload);
          break;
        case "projectUpdated":
          if (store().project?.id === event.payload.id) {
            store().setProject(event.payload);
            void refreshTree(backend, event.payload.id);
          }
          void refreshRecent(backend);
          break;
      }
    };

    const start = async () => {
      try {
        const stop = await backend.subscribe(handle);
        if (disposed) {
          stop();
          return;
        }
        unsubscribe = stop;
        const [info, settings, report, jobs, logs] = await Promise.all([
          backend.appInfo(),
          backend.getSettings(),
          backend.toolchainReport(),
          backend.listJobs(),
          backend.recentLogs(2000),
        ]);
        if (disposed) return;
        store().setInfo(info);
        store().setSettings(settings);
        if (report) store().setToolchain(report);
        store().setJobs(jobs);
        store().setLogs(logs);
        store().setBackendError(null);
        await refreshRecent(backend);
      } catch (error) {
        if (!disposed) store().setBackendError(errorMessage(error));
      }
    };

    void start();

    const reportError = (event: ErrorEvent) => {
      void backend.writeLog("error", `Unhandled UI error: ${event.message}`);
    };
    const reportRejection = (event: PromiseRejectionEvent) => {
      void backend.writeLog("error", `Unhandled UI promise rejection: ${errorMessage(event.reason)}`);
    };
    window.addEventListener("error", reportError);
    window.addEventListener("unhandledrejection", reportRejection);

    return () => {
      disposed = true;
      unsubscribe?.();
      window.removeEventListener("error", reportError);
      window.removeEventListener("unhandledrejection", reportRejection);
    };
  }, [backend]);
}
