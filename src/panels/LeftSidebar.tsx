import type { ComponentType } from "react";
import { House, Settings, Wrench } from "lucide-react";

import { useAppStore, type ScreenId } from "../stores/appStore";
import { PanelHeader } from "./PanelHeader";
import { ProjectExplorer } from "./ProjectExplorer";

const SCREENS: { label: string; icon: ComponentType<{ size?: number; className?: string }>; screen: ScreenId }[] = [
  { label: "Welcome", icon: House, screen: "welcome" },
  { label: "Toolchain Manager", icon: Wrench, screen: "toolchain" },
  { label: "Settings", icon: Settings, screen: "settings" },
];

function SectionTitle({ children }: { children: string }) {
  return <div className="px-3 pb-1 pt-2 text-[10px] font-semibold uppercase tracking-wider text-fg-secondary/80">{children}</div>;
}

export function LeftSidebar({ onClose }: { onClose: () => void }) {
  const screen = useAppStore((state) => state.screen);
  const openScreen = useAppStore((state) => state.openScreen);

  return (
    <aside className="flex h-full flex-col bg-bg-secondary" aria-label="Explorer">
      <PanelHeader title="Explorer" onClose={onClose} />
      <div className="min-h-0 flex-1 overflow-y-auto">
        <SectionTitle>Project files</SectionTitle>
        <ProjectExplorer />

        <SectionTitle>Workspace</SectionTitle>
        {SCREENS.map(({ label, icon: Icon, screen: target }) => {
          const active = target === screen;
          return (
            <button
              key={target}
              type="button"
              aria-current={active ? "page" : undefined}
              onClick={() => openScreen(target)}
              className={`flex w-full items-center gap-2 px-3 py-1 text-left text-[12px] ${
                active ? "border-l-2 border-brand-bright bg-brand/15 pl-[10px] text-fg-primary" : "text-fg-secondary hover:bg-bg-panel hover:text-fg-primary"
              }`}
            >
              <Icon size={14} className={active ? "text-brand-bright" : undefined} />
              <span className="truncate">{label}</span>
            </button>
          );
        })}
      </div>
    </aside>
  );
}
