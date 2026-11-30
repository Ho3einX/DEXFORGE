import { CircleAlert, CircleCheck, Loader2, Wrench } from "lucide-react";

import { isJobActive, sortedJobs, useAppStore } from "../stores/appStore";

export function StatusBar() {
  const jobs = useAppStore((state) => state.jobs);
  const toolchain = useAppStore((state) => state.toolchain);
  const backendError = useAppStore((state) => state.backendError);
  const openScreen = useAppStore((state) => state.openScreen);
  const setBottomTab = useAppStore((state) => state.setBottomTab);
  const setPanelVisible = useAppStore((state) => state.setPanelVisible);
  const active = sortedJobs(jobs).filter(isJobActive);
  const total = toolchain?.tools.length ?? 0;

  return (
    <footer className="flex h-6 shrink-0 items-center gap-4 border-t border-line bg-bg-secondary px-3 text-[11px] text-fg-secondary">
      {backendError ? (
        <span className="flex items-center gap-1 text-danger">
          <CircleAlert size={12} /> Core unavailable
        </span>
      ) : (
        <span className="flex items-center gap-1">
          <CircleCheck size={12} className="text-success" /> Core ready
        </span>
      )}
      <button
        type="button"
        className="flex items-center gap-1 hover:text-fg-primary"
        onClick={() => openScreen("toolchain")}
      >
        <Wrench size={12} />
        {toolchain ? `Toolchain ${toolchain.available}/${total} available` : "Toolchain not checked"}
      </button>
      <button
        type="button"
        className="flex items-center gap-1 hover:text-fg-primary"
        onClick={() => {
          setPanelVisible("bottom", true);
          setBottomTab("tasks");
        }}
      >
        {active.length > 0 ? (
          <>
            <Loader2 size={12} className="animate-spin text-brand-bright" />
            {active[0].title}
            {active[0].progress !== null && ` ${Math.round(active[0].progress * 100)}%`}
            {active.length > 1 && ` (+${active.length - 1})`}
          </>
        ) : (
          "No running tasks"
        )}
      </button>
    </footer>
  );
}
