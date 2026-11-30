import { useEffect, useMemo } from "react";

import { StatusBar } from "./components/StatusBar";
import { TopMenu, type MenuDefinition } from "./components/TopMenu";
import { useBackendBootstrap } from "./hooks/useBackendBootstrap";
import { useToolchainActions } from "./hooks/useToolchainActions";
import { IdeLayout } from "./layouts/IdeLayout";
import { SettingsPage } from "./pages/SettingsPage";
import { ToolchainPage } from "./pages/ToolchainPage";
import { WelcomePage } from "./pages/WelcomePage";
import { useBackend } from "./services/BackendContext";
import { useAppStore } from "./stores/appStore";

function useShortcuts() {
  const togglePanel = useAppStore((state) => state.togglePanel);
  const openScreen = useAppStore((state) => state.openScreen);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey)) return;
      const key = event.key.toLowerCase();
      if (key === "b") togglePanel("left");
      else if (key === "j") togglePanel("bottom");
      else if (key === ",") openScreen("settings");
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [togglePanel, openScreen]);
}

export function App() {
  useBackendBootstrap();
  useShortcuts();
  const backend = useBackend();
  const screen = useAppStore((state) => state.screen);
  const panels = useAppStore((state) => state.panels);
  const backendError = useAppStore((state) => state.backendError);
  const { detect, detecting } = useToolchainActions();

  const menus = useMemo<MenuDefinition[]>(() => {
    const store = useAppStore.getState();
    return [
      {
        id: "file",
        label: "File",
        items: [
          { id: "open-apk", label: "Open APK…", laterPhase: true },
          { id: "recent", label: "Open Recent", laterPhase: true },
          { id: "save", label: "Save", shortcut: "Ctrl+S", laterPhase: true },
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
          { id: "reset-layout", label: "Reset Layout", separatorBefore: true, onSelect: () => store.resetLayout() },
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
  }, [backend, panels, detect, detecting]);

  return (
    <div className="flex h-full flex-col">
      <TopMenu menus={menus} />
      {backendError && (
        <div role="alert" className="border-b border-danger/40 bg-danger/10 px-3 py-1 text-[12px] text-danger">
          {backendError}
        </div>
      )}
      <IdeLayout>
        {screen === "welcome" && <WelcomePage />}
        {screen === "toolchain" && <ToolchainPage />}
        {screen === "settings" && <SettingsPage />}
      </IdeLayout>
      <StatusBar />
    </div>
  );
}
