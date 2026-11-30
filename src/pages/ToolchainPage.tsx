import { useState } from "react";
import { FolderOpen, Pencil, RefreshCw, RotateCcw } from "lucide-react";

import { ToolStateBadge } from "../components/StatusBadge";
import { useToolchainActions } from "../hooks/useToolchainActions";
import { errorMessage } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { useAppStore } from "../stores/appStore";
import type { ToolStatus } from "../types/backend";

function PathEditor({ tool, initial, onDone }: { tool: ToolStatus; initial: string; onDone: () => void }) {
  const backend = useBackend();
  const { setToolPath } = useToolchainActions();
  const [value, setValue] = useState(initial);
  const [error, setError] = useState<string | null>(null);

  const browse = async (directory: boolean) => {
    try {
      const picked = await backend.pickPath({ directory, title: `Locate ${tool.name}` });
      if (picked) setValue(picked);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const save = async () => {
    if (!value.trim()) {
      setError("Enter a path, or use Clear to return to automatic detection.");
      return;
    }
    const failure = await setToolPath(tool.id, value.trim());
    if (failure) setError(failure);
    else onDone();
  };

  return (
    <div className="mt-2 space-y-1">
      <div className="flex items-center gap-1">
        <input
          className="field font-mono"
          aria-label={`${tool.name} path`}
          placeholder="Path to the executable, .jar file, or its folder"
          value={value}
          onChange={(event) => setValue(event.target.value)}
        />
        <button type="button" className="btn" onClick={() => browse(false)}>
          <FolderOpen size={12} /> File
        </button>
        <button type="button" className="btn" onClick={() => browse(true)}>
          <FolderOpen size={12} /> Folder
        </button>
        <button type="button" className="btn btn-primary" onClick={save}>
          Save
        </button>
        <button type="button" className="btn" onClick={onDone}>
          Cancel
        </button>
      </div>
      {error && <p className="text-[11px] text-danger">{error}</p>}
    </div>
  );
}

const SOURCE_LABELS: Record<string, string> = {
  configured: "Configured path",
  javaHome: "JAVA_HOME",
  managed: "Managed tools folder",
  androidSdk: "Android SDK build-tools",
  systemPath: "System PATH",
};

function ToolDetails({ tool }: { tool: ToolStatus }) {
  const rows: [string, string | null][] = [
    ["Source", tool.source ? SOURCE_LABELS[tool.source] : null],
    ["Launcher", tool.launcher === "javaJar" ? "java -jar" : tool.launcher ? "executable" : null],
    ["Minimum", tool.minVersion],
    ["Probe", tool.command],
  ];
  return (
    <div className="mt-1.5 space-y-1.5 text-[11px]" aria-label={`${tool.name} details`}>
      <dl className="grid grid-cols-[80px_1fr] gap-x-2 gap-y-0.5">
        {rows.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-fg-secondary">{label}</dt>
            <dd className="selectable break-all font-mono">{value ?? "—"}</dd>
          </div>
        ))}
      </dl>
      {tool.outputExcerpt && (
        <pre className="selectable max-h-32 overflow-auto rounded border border-line bg-bg-primary p-2 font-mono text-fg-secondary">{tool.outputExcerpt}</pre>
      )}
      {tool.checked.length > 0 && (
        <ul className="space-y-0.5">
          {tool.checked.map((candidate) => (
            <li key={candidate.path} className="selectable break-all font-mono text-fg-secondary">
              {candidate.path} · {SOURCE_LABELS[candidate.source]} · {candidate.outcome}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function ToolRow({ tool, override }: { tool: ToolStatus; override: string | undefined }) {
  const selected = useAppStore((state) => state.selectedTool === tool.id);
  const selectTool = useAppStore((state) => state.selectTool);
  const { setToolPath, available, error } = useToolchainActions();
  const [editing, setEditing] = useState(false);
  const needsHelp = tool.state !== "available";

  return (
    <li
      className={`border-b border-line px-4 py-2 ${selected ? "bg-brand/10" : "hover:bg-bg-secondary"}`}
      onClick={() => selectTool(tool.id)}
      data-testid={`tool-${tool.id}`}
    >
      <div className="flex items-center gap-3">
        <div className="w-40 shrink-0">
          <div className="text-[13px] font-medium">{tool.name}</div>
          <div className="text-[11px] text-fg-secondary">{tool.purpose}</div>
        </div>
        <div className="w-24 shrink-0">
          <ToolStateBadge state={tool.state} />
        </div>
        <div className="w-24 shrink-0 font-mono text-[12px]">{tool.version ?? "—"}</div>
        <div className="selectable min-w-0 flex-1 truncate font-mono text-[11px] text-fg-secondary" title={tool.path ?? undefined}>
          {tool.path ?? "Not found"}
        </div>
        <div className="flex shrink-0 items-center gap-1" onClick={(event) => event.stopPropagation()}>
          <button type="button" className="btn py-0.5" disabled={!available} onClick={() => setEditing(!editing)} aria-label={`Set path for ${tool.name}`}>
            <Pencil size={11} /> Set path
          </button>
          {override && (
            <button type="button" className="btn py-0.5" onClick={() => setToolPath(tool.id, null)} aria-label={`Clear path for ${tool.name}`}>
              <RotateCcw size={11} /> Clear
            </button>
          )}
        </div>
      </div>
      {error && !editing && <p className="mt-1 text-[11px] text-danger">{error}</p>}
      {override && <div className="mt-1 text-[11px] text-fg-secondary">Configured override: <span className="selectable font-mono">{override}</span></div>}
      {needsHelp && (
        <div className="mt-1.5 rounded border border-line bg-bg-primary p-2 text-[11px] leading-4">
          {tool.message && <p className={tool.state === "missing" ? "text-fg-secondary" : "text-warning"}>{tool.message}</p>}
          <p className="text-fg-primary">{tool.guidance}</p>
          <p className="selectable mt-0.5 text-fg-secondary">{tool.homepage}</p>
        </div>
      )}
      {selected && <ToolDetails tool={tool} />}
      {editing && (
        <div onClick={(event) => event.stopPropagation()}>
          <PathEditor tool={tool} initial={override ?? tool.path ?? ""} onDone={() => setEditing(false)} />
        </div>
      )}
    </li>
  );
}

export function ToolchainPage() {
  const toolchain = useAppStore((state) => state.toolchain);
  const overrides = useAppStore((state) => state.settings?.toolchain.toolPaths ?? {});
  const { detect, detecting, error, available } = useToolchainActions();

  return (
    <div className="flex h-full flex-col">
      <div className="flex shrink-0 items-center gap-3 border-b border-line px-4 py-2">
        <div>
          <h1 className="text-[14px] font-semibold">Toolchain Manager</h1>
          <p className="text-[11px] text-fg-secondary">
            {toolchain
              ? `${toolchain.available} available · ${toolchain.problems} with problems · ${toolchain.missing} missing · checked ${new Date(toolchain.checkedAt).toLocaleString()}`
              : "Not checked yet"}
          </p>
        </div>
        <button type="button" className="btn btn-primary ml-auto" onClick={detect} disabled={!available || detecting}>
          <RefreshCw size={12} className={detecting ? "animate-spin" : undefined} />
          {detecting ? "Detecting…" : "Re-detect"}
        </button>
      </div>
      {error && <p className="border-b border-line px-4 py-1.5 text-[12px] text-danger">{error}</p>}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {toolchain ? (
          <>
            <ul aria-label="Detected tools">
              {toolchain.tools.map((tool) => (
                <ToolRow key={tool.id} tool={tool} override={overrides[tool.id]} />
              ))}
            </ul>
            <div className="grid grid-cols-2 gap-4 px-4 py-3 text-[11px]">
              <div>
                <div className="mb-1 uppercase tracking-wider text-fg-secondary">Managed tools folders searched</div>
                <ul className="selectable space-y-0.5 font-mono">
                  {toolchain.managedDirs.map((dir) => (
                    <li key={dir} className="break-all">
                      {dir}
                    </li>
                  ))}
                </ul>
              </div>
              <div>
                <div className="mb-1 uppercase tracking-wider text-fg-secondary">Android SDK roots searched</div>
                {toolchain.sdkRoots.length === 0 ? (
                  <p className="text-fg-secondary">None. Set ANDROID_HOME or Settings › Toolchain › Android SDK root.</p>
                ) : (
                  <ul className="selectable space-y-0.5 font-mono">
                    {toolchain.sdkRoots.map((dir) => (
                      <li key={dir} className="break-all">
                        {dir}
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            </div>
          </>
        ) : (
          <p className="px-4 py-3 text-[12px] text-fg-secondary">
            {available ? "No detection results yet. Run Re-detect to probe every tool." : "Toolchain detection needs the desktop app with its Rust core."}
          </p>
        )}
      </div>
    </div>
  );
}
