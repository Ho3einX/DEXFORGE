import { useEffect } from "react";
import { AlertTriangle, CheckCircle2, FileWarning, Info, Loader2, Lock, Save, X } from "lucide-react";

import { CodeEditor } from "../editors/CodeEditor";
import { useEditorActions } from "../hooks/useEditorActions";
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

function ValidationStatus({ tab }: { tab: EditorTab }) {
  switch (tab.validation) {
    case "running":
      return (
        <span className="flex items-center gap-1 text-fg-secondary">
          <Loader2 size={11} className="animate-spin" /> Checking with smali…
        </span>
      );
    case "valid":
      return (
        <span className="flex items-center gap-1 text-success">
          <CheckCircle2 size={11} /> smali assembles this file
        </span>
      );
    case "invalid":
      return (
        <span className="flex items-center gap-1 text-danger">
          <AlertTriangle size={11} /> {tab.diagnostics.length} smali {tab.diagnostics.length === 1 ? "error" : "errors"}
          {tab.diagnostics[0]?.line ? ` (line ${tab.diagnostics[0].line})` : ""}
        </span>
      );
    case "unavailable":
      return <span className="text-warning">{tab.validationMessage}</span>;
    default:
      return null;
  }
}

function EditorBar({ tab }: { tab: EditorTab }) {
  const { save } = useEditorActions();
  const file = tab.file;
  if (!file) return null;
  if (!file.editable) {
    const java = file.language === "java";
    return (
      <div role="note" className="flex shrink-0 items-center gap-2 border-b border-line bg-bg-secondary px-3 py-1 text-[11px] text-fg-secondary">
        <Lock size={11} className="text-warning" />
        {java
          ? "Read-only JADX output. Java recompilation is not part of the MVP; make changes in the Smali files."
          : "Read-only. Only Smali, XML, YAML and JSON files of the decoded project can be edited."}
      </div>
    );
  }
  return (
    <div className="flex shrink-0 items-center gap-3 border-b border-line bg-bg-secondary px-3 py-1 text-[11px]">
      <span className="text-fg-secondary">{tab.saving ? "Saving…" : tab.dirty ? "Modified" : "Saved"}</span>
      <ValidationStatus tab={tab} />
      {tab.saveError && (
        <span role="alert" className="truncate text-danger">
          Save failed: {tab.saveError}
        </span>
      )}
      <button
        type="button"
        onClick={() => void save(tab.path)}
        disabled={!tab.dirty || tab.saving}
        className="ml-auto flex items-center gap-1 rounded px-1.5 py-0.5 text-brand-bright enabled:hover:bg-bg-panel disabled:text-fg-secondary/60"
      >
        <Save size={11} /> Save
      </button>
    </div>
  );
}

export function FileView({ tab }: { tab: EditorTab }) {
  const editTab = useAppStore((state) => state.editTab);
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
  return (
    <div className="flex h-full flex-col">
      <EditorBar tab={tab} />
      <div className="min-h-0 flex-1">
        <CodeEditor
          value={tab.content ?? file.content ?? ""}
          language={file.language}
          readOnly={!file.editable}
          path={file.path}
          ariaLabel={file.path}
          markers={tab.diagnostics}
          reveal={tab.reveal}
          onChange={file.editable ? (value) => editTab(tab.path, value) : undefined}
        />
      </div>
    </div>
  );
}

function useSaveShortcuts() {
  const { saveActive, saveAll } = useEditorActions();
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "s") return;
      event.preventDefault();
      event.stopPropagation();
      void (event.shiftKey ? saveAll() : saveActive());
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [saveActive, saveAll]);
}

export function ProjectPage() {
  const project = useAppStore((state) => state.project);
  const tabs = useAppStore((state) => state.tabs);
  const activeTab = useAppStore((state) => state.activeTab);
  const setActiveTab = useAppStore((state) => state.setActiveTab);
  const { closeTab } = useEditorActions();
  useSaveShortcuts();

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
              <button
                type="button"
                role="tab"
                aria-selected={selected}
                title={tab.dirty ? `${tab.path} (unsaved changes)` : tab.path}
                onClick={() => setActiveTab(tab.path)}
                className={`flex h-full items-center gap-1 pl-3 pr-1 text-[12px] hover:text-fg-primary ${tab.file && !tab.file.editable ? "italic" : ""}`}
              >
                {tab.name}
                {tab.dirty && (
                  <span aria-label="unsaved changes" className="text-warning">
                    ●
                  </span>
                )}
              </button>
              <button type="button" aria-label={`Close ${tab.name}`} onClick={() => void closeTab(tab.path)} className="mr-1 rounded p-0.5 hover:bg-bg-panel">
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
