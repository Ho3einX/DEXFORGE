import { FileArchive, FolderOpen, RefreshCw, Settings, Trash2, Wrench } from "lucide-react";

import { Logo } from "../components/Logo";
import { ToolStateBadge } from "../components/StatusBadge";
import { useProjectActions } from "../hooks/useProjectActions";
import { useToolchainActions } from "../hooks/useToolchainActions";
import { useAppStore } from "../stores/appStore";

export function WelcomePage() {
  const toolchain = useAppStore((state) => state.toolchain);
  const openScreen = useAppStore((state) => state.openScreen);
  const selectTool = useAppStore((state) => state.selectTool);
  const recent = useAppStore((state) => state.recent);
  const { detect, detecting, error, available } = useToolchainActions();
  const { openApk, openRecent, removeRecent } = useProjectActions();

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-4xl px-8 py-10">
        <div className="flex items-center gap-3">
          <Logo size={36} />
          <div>
            <h1 className="text-[20px] font-semibold tracking-wide">DEXFORGE</h1>
            <p className="text-[12px] text-fg-secondary">Android reverse engineering workstation</p>
          </div>
        </div>

        <div className="mt-8 grid grid-cols-1 gap-8 md:grid-cols-[minmax(0,1fr)_minmax(0,1.3fr)]">
          <section aria-labelledby="start-heading">
            <h2 id="start-heading" className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">
              Start
            </h2>
            <ul className="space-y-1">
              <li>
                <button
                  type="button"
                  disabled={!available}
                  onClick={() => void openApk()}
                  className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[13px] text-brand-bright enabled:hover:bg-bg-panel disabled:text-fg-secondary/60"
                >
                  <FileArchive size={15} /> Open APK…
                </button>
              </li>
              <li>
                <button type="button" onClick={() => openScreen("toolchain")} className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[13px] text-brand-bright hover:bg-bg-panel">
                  <Wrench size={15} /> Toolchain Manager
                </button>
              </li>
              <li>
                <button type="button" onClick={() => openScreen("settings")} className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[13px] text-brand-bright hover:bg-bg-panel">
                  <Settings size={15} /> Settings
                </button>
              </li>
            </ul>

            <h2 id="recent-heading" className="mb-2 mt-8 text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">
              Recent projects
            </h2>
            {recent.length === 0 ? (
              <p className="px-2 text-[12px] text-fg-secondary">No recent projects. Open an APK to create one.</p>
            ) : (
              <ul aria-labelledby="recent-heading" className="space-y-0.5">
                {recent.map((entry) => (
                  <li key={entry.id} className="group flex items-center rounded hover:bg-bg-panel">
                    <button
                      type="button"
                      disabled={!entry.available}
                      onClick={() => void openRecent(entry.id)}
                      title={entry.available ? entry.projectDir : `Missing: ${entry.projectDir}`}
                      className="flex min-w-0 flex-1 items-center gap-2 px-2 py-1 text-left text-[12px] disabled:opacity-60"
                    >
                      <FolderOpen size={14} className="shrink-0 text-brand-bright" />
                      <span className="truncate">{entry.name}</span>
                      <span className="truncate font-mono text-[11px] text-fg-secondary">
                        {entry.available ? (entry.packageName ?? "") : "project folder missing"}
                      </span>
                    </button>
                    <button
                      type="button"
                      aria-label={`Remove ${entry.name} from recent projects`}
                      title="Remove from list (files are kept)"
                      onClick={() => void removeRecent(entry.id)}
                      className="mr-1 rounded p-1 text-fg-secondary opacity-0 hover:text-fg-primary focus:opacity-100 group-hover:opacity-100"
                    >
                      <Trash2 size={12} />
                    </button>
                  </li>
                ))}
              </ul>
            )}

            <h2 className="mb-2 mt-8 text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">Setup</h2>
            <ol className="list-decimal space-y-1 pl-6 text-[12px] leading-5 text-fg-secondary">
              <li>Install a JDK 17 or newer and set JAVA_HOME.</li>
              <li>
                Run <code className="rounded bg-bg-panel px-1 font-mono text-fg-primary">npm run tools:fetch</code> to download the pinned JADX, Apktool and Smali releases.
              </li>
              <li>Install Android SDK Build-Tools and set ANDROID_HOME.</li>
              <li>Re-detect the toolchain below.</li>
            </ol>
          </section>

          <section aria-labelledby="toolchain-heading">
            <div className="mb-2 flex items-center">
              <h2 id="toolchain-heading" className="text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">
                Toolchain
              </h2>
              <button type="button" className="btn ml-auto py-0.5" onClick={detect} disabled={!available || detecting}>
                <RefreshCw size={12} className={detecting ? "animate-spin" : undefined} /> {detecting ? "Detecting…" : "Re-detect"}
              </button>
            </div>
            {error && <p className="mb-2 text-[12px] text-danger">{error}</p>}
            {toolchain ? (
              <ul className="divide-y divide-line rounded border border-line bg-bg-secondary">
                {toolchain.tools.map((tool) => (
                  <li key={tool.id}>
                    <button
                      type="button"
                      className="flex w-full items-center gap-3 px-3 py-1.5 text-left hover:bg-bg-panel"
                      onClick={() => {
                        selectTool(tool.id);
                        openScreen("toolchain");
                      }}
                    >
                      <span className="w-28 text-[12px]">{tool.name}</span>
                      <span className="w-20 font-mono text-[11px] text-fg-secondary">{tool.version ?? "—"}</span>
                      <span className="ml-auto">
                        <ToolStateBadge state={tool.state} />
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="rounded border border-line bg-bg-secondary px-3 py-3 text-[12px] text-fg-secondary">
                {available ? "The toolchain has not been checked yet." : "Toolchain detection needs the desktop app."}
              </p>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
