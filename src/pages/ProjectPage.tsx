import { FileWarning, Info, X } from "lucide-react";

import { CodeEditor } from "../editors/CodeEditor";
import { formatBytes } from "../panels/explorerTree";
import { INFO_TAB, useAppStore, type EditorTab } from "../stores/appStore";
import { ProjectInfoView } from "./ProjectInfoView";

function Notice({ title, detail }: { title: string; detail: string }) {
  return (
    <div className="flex h-full items-center justify-center p-6">
      <div className="max-w-md rounded border border-line bg-bg-secondary px-4 py-3 text-[12px]">
        <div className="flex items-center gap-2 font-medium">
          <FileWarning size={14} className="text-warning" /> {title}
        </div>
        <p className="mt-1 text-fg-secondary">{detail}</p>
      </div>
    </div>
  );
}

export function FileView({ tab }: { tab: EditorTab }) {
  if (tab.error) return <Notice title="The file could not be opened" detail={tab.error} />;
  const file = tab.file;
  if (!file) return <div className="p-3 text-[12px] text-fg-secondary">Loading {tab.name}…</div>;
  if (file.kind === "binary") {
    return <Notice title="Binary file" detail={`${file.path} is ${formatBytes(file.size)} of binary data and is not shown as text.`} />;
  }
  if (file.kind === "tooLarge") {
    return (
      <Notice
        title="File too large to view"
        detail={`${file.path} is ${formatBytes(file.size)}, above the ${formatBytes(file.limit)} viewer limit.`}
      />
    );
  }
  return <CodeEditor value={file.content ?? ""} language={file.language} readOnly ariaLabel={file.path} />;
}

export function ProjectPage() {
  const project = useAppStore((state) => state.project);
  const tabs = useAppStore((state) => state.tabs);
  const activeTab = useAppStore((state) => state.activeTab);
  const setActiveTab = useAppStore((state) => state.setActiveTab);
  const closeTab = useAppStore((state) => state.closeTab);

  if (!project) return <Notice title="No project open" detail="Open an APK from the File menu or the Welcome screen." />;
  const current = tabs.find((tab) => tab.path === activeTab);

  return (
    <div className="flex h-full flex-col">
      <div role="tablist" aria-label="Open files" className="flex h-8 shrink-0 items-end overflow-x-auto border-b border-line bg-bg-secondary">
        <button
          type="button"
          role="tab"
          aria-selected={!current}
          onClick={() => setActiveTab(INFO_TAB)}
          className={`flex h-full items-center gap-1.5 border-r border-line px-3 text-[12px] ${!current ? "bg-bg-primary text-fg-primary" : "text-fg-secondary hover:text-fg-primary"}`}
        >
          <Info size={12} className="text-brand-bright" /> Project Info
        </button>
        {tabs.map((tab) => {
          const selected = tab.path === activeTab;
          return (
            <div
              key={tab.path}
              className={`group flex h-full items-center border-r border-line ${selected ? "bg-bg-primary text-fg-primary" : "text-fg-secondary"}`}
            >
              <button type="button" role="tab" aria-selected={selected} title={tab.path} onClick={() => setActiveTab(tab.path)} className="h-full pl-3 pr-1 text-[12px] hover:text-fg-primary">
                {tab.name}
              </button>
              <button type="button" aria-label={`Close ${tab.name}`} onClick={() => closeTab(tab.path)} className="mr-1 rounded p-0.5 hover:bg-bg-panel">
                <X size={11} />
              </button>
            </div>
          );
        })}
      </div>
      <div className="min-h-0 flex-1" role="tabpanel">
        {current ? <FileView key={current.path} tab={current} /> : <ProjectInfoView project={project} />}
      </div>
    </div>
  );
}
