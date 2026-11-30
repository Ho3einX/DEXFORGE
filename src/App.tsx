import { useEffect, useMemo } from "react";

import { ConfirmDialog } from "./components/ConfirmDialog";
import { StatusBar } from "./components/StatusBar";
import { TopMenu, type MenuDefinition } from "./components/TopMenu";
import { useBackendBootstrap } from "./hooks/useBackendBootstrap";
import { useEditorActions } from "./hooks/useEditorActions";
import { useProjectActions } from "./hooks/useProjectActions";
import { useToolchainActions } from "./hooks/useToolchainActions";
import { IdeLayout } from "./layouts/IdeLayout";
import { ProjectPage } from "./pages/ProjectPage";
import { SettingsPage } from "./pages/SettingsPage";
import { ToolchainPage } from "./pages/ToolchainPage";
import { WelcomePage } from "./pages/WelcomePage";
import { useBackend } from "./services/BackendContext";
import { useAppStore } from "./stores/appStore";

function showSearch() {
  const store = useAppStore.getState();
  store.setPanelVisible("bottom", true);
  store.setBottomTab("search");
}

function useShortcuts(openApk: () => Promise<void>) {
  const togglePanel = useAppStore((state) => state.togglePanel);
  const openScreen = useAppStore((state) => state.openScreen);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey)) return;
      const key = event.key.toLowerCase();
      if (event.shiftKey && key === "f") showSearch();
      else if (key === "b") togglePanel("left");
      else if (key === "j") togglePanel("bottom");
      else if (key === ",") openScreen("settings");
      else if (key === "o") void openApk();
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [togglePanel, openScreen, openApk]);
}

export function App() {
  useBackendBootstrap();
  const backend = useBackend();
  const screen = useAppStore((state) => state.screen);
  const panels = useAppStore((state) => state.panels);
  const backendError = useAppStore((state) => state.backendError);
  const projectError = useAppStore((state) => state.projectError);
  const project = useAppStore((state) => state.project);
  const recent = useAppStore((state) => state.recent);
  const { detect, detecting } = useToolchainActions();
  const tabs = useAppStore((state) => state.tabs);
  const activeTab = useAppStore((state) => state.activeTab);
  const { openApk, openRecent, decode, disassemble, decompileJava } = useProjectActions();
  const editor = useEditorActions();
  useShortcuts(openApk);
  const activeDirty = tabs.some((tab) => tab.path === activeTab && tab.dirty);
  const anyDirty = tabs.some((tab) => tab.dirty);

  const menus = useMemo<MenuDefinition[]>(() => {
    const store = useAppStore.getState();
    return [
      {
        id: "file",
        label: "File",
        items: [
          { id: "open-apk", label: "Open APK…", shortcut: "Ctrl+O", disabled: !backend.available, onSelect: () => void openApk() },
          {
            id: "recent",
            label: "Open Recent",
            children: recent.map((entry) => ({
              id: `recent-${entry.id}`,
              label: entry.name,
              shortcut: entry.available ? (entry.packageName ?? undefined) : "missing",
              disabled: !entry.available,
              onSelect: () => void openRecent(entry.id),
            })),
          },
          { id: "save", label: "Save", shortcut: "Ctrl+S", separatorBefore: true, disabled: !activeDirty, onSelect: () => void editor.saveActive() },
          { id: "save-all", label: "Save All", shortcut: "Ctrl+Shift+S", disabled: !anyDirty, onSelect: () => void editor.saveAll() },
          { id: "close-project", label: "Close Project", disabled: !project, onSelect: () => void editor.closeProject() },
          { id: "file-settings", label: "Settings", shortcut: "Ctrl+,", separatorBefore: true, onSelect: () => store.openScreen("settings") },
          { id: "exit", label: "Exit", separatorBefore: true, disabled: !backend.available, onSelect: () => void backend.closeWindow() },
        ],
      },
      {
        id: "view",
        label: "View",
        items: [
          { id: "toggle-left", label: "Explorer", shortcut: "Ctrl+B", checked: panels.left, onSelect: () => store.togglePanel("left") },
          { id: "toggle-bottom", label: "Output Panel", shortcut: "Ctrl+J", checked: panels.bottom, onSelect: () => store.togglePanel("bottom") },
          {
            id: "show-logs",
            label: "Log",
            separatorBefore: true,
            onSelect: () => {
              store.setPanelVisible("bottom", true);
              store.setBottomTab("logs");
            },
          },
          {
            id: "show-tasks",
            label: "Tasks",
            onSelect: () => {
              store.setPanelVisible("bottom", true);
              store.setBottomTab("tasks");
            },
          },
          { id: "show-search", label: "Search", onSelect: showSearch },
          { id: "reset-layout", label: "Reset Layout", separatorBefore: true, onSelect: () => store.resetLayout() },
        ],
      },
      {
        id: "project",
        label: "Project",
        items: [
          { id: "find-in-smali", label: "Find in Smali Files…", shortcut: "Ctrl+Shift+F", disabled: !project, onSelect: showSearch },
          { id: "decode", label: "Decode Again (Apktool)", separatorBefore: true, disabled: !project, onSelect: () => void decode() },
          { id: "disassemble", label: "Disassemble Smali (baksmali)", disabled: !project?.decodedAt, onSelect: () => void disassemble() },
          { id: "decompile-java", label: "Decompile to Java (JADX)", disabled: !project, onSelect: () => void decompileJava() },
        ],
      },
      {
        id: "build",
        label: "Build",
        items: [
          { id: "rebuild", label: "Rebuild APK", laterPhase: true },
          { id: "sign", label: "Align and Sign…", laterPhase: true },
          { id: "verify", label: "Verify Signature", laterPhase: true },
        ],
      },
      {
        id: "tools",
        label: "Tools",
        items: [
          { id: "toolchain", label: "Toolchain Manager", onSelect: () => store.openScreen("toolchain") },
          { id: "redetect", label: detecting ? "Detecting Toolchain…" : "Re-detect Toolchain", disabled: !backend.available || detecting, onSelect: () => void detect() },
        ],
      },
    ];
  }, [backend, panels, detect, detecting, openApk, openRecent, recent, project, editor, decode, disassemble, decompileJava, activeDirty, anyDirty]);

  return (
    <div className="flex h-full flex-col">
      <TopMenu menus={menus} />
      {backendError && (
        <div role="alert" className="border-b border-danger/40 bg-danger/10 px-3 py-1 text-[12px] text-danger">
          {backendError}
        </div>
      )}
      {projectError && (
        <div role="alert" className="flex items-start gap-2 border-b border-danger/40 bg-danger/10 px-3 py-1 text-[12px] text-danger">
          <span className="flex-1 whitespace-pre-wrap break-words">{projectError}</span>
          <button type="button" className="underline" onClick={() => useAppStore.getState().setProjectError(null)}>
            Dismiss
          </button>
        </div>
      )}
      <IdeLayout>
        {screen === "welcome" && <WelcomePage />}
        {screen === "toolchain" && <ToolchainPage />}
        {screen === "settings" && <SettingsPage />}
        {screen === "project" && <ProjectPage />}
      </IdeLayout>
      <StatusBar />
      <ConfirmDialog />
    </div>
  );
}
