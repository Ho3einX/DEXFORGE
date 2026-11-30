import { ListChecks, ScrollText, Search } from "lucide-react";

import { useAppStore, type BottomTab } from "../stores/appStore";
import { LogsPanel } from "./LogsPanel";
import { PanelHeader } from "./PanelHeader";
import { SearchPanel } from "./SearchPanel";
import { TasksPanel } from "./TasksPanel";

const TABS: { id: BottomTab; label: string; icon: typeof ListChecks }[] = [
  { id: "logs", label: "Log", icon: ScrollText },
  { id: "tasks", label: "Tasks", icon: ListChecks },
  { id: "search", label: "Search", icon: Search },
];

export function BottomPanel({ onClose }: { onClose: () => void }) {
  const tab = useAppStore((state) => state.bottomTab);
  const setTab = useAppStore((state) => state.setBottomTab);
  return (
    <section className="flex h-full flex-col bg-bg-secondary" aria-label="Bottom panel">
      <PanelHeader
        title="Output"
        onClose={onClose}
        actions={
          <div role="tablist" className="mr-2 flex items-center gap-0.5">
            {TABS.map(({ id, label, icon: Icon }) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={tab === id}
                onClick={() => setTab(id)}
                className={`flex items-center gap-1 rounded px-2 py-0.5 text-[11px] ${tab === id ? "bg-bg-panel text-fg-primary" : "text-fg-secondary hover:text-fg-primary"}`}
              >
                <Icon size={12} /> {label}
              </button>
            ))}
          </div>
        }
      />
      <div className="min-h-0 flex-1" role="tabpanel">
        {tab === "tasks" ? <TasksPanel /> : tab === "search" ? <SearchPanel /> : <LogsPanel />}
      </div>
    </section>
  );
}
