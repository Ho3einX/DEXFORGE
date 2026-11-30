import { useEffect, type ReactNode } from "react";
import { Group, Panel, Separator, useDefaultLayout, usePanelRef } from "react-resizable-panels";

import { BottomPanel } from "../panels/BottomPanel";
import { LeftSidebar } from "../panels/LeftSidebar";
import { useAppStore, type PanelVisibility } from "../stores/appStore";

function useSyncedPanel(panel: keyof PanelVisibility) {
  const ref = usePanelRef();
  const visible = useAppStore((state) => state.panels[panel]);
  const setPanelVisible = useAppStore((state) => state.setPanelVisible);

  useEffect(() => {
    const handle = ref.current;
    if (!handle) return;
    if (visible && handle.isCollapsed()) handle.expand();
    if (!visible && !handle.isCollapsed()) handle.collapse();
  }, [ref, visible]);

  const onResize = () => {
    const handle = ref.current;
    if (!handle) return;
    const collapsed = handle.isCollapsed();
    if (collapsed === visible) setPanelVisible(panel, !collapsed);
  };

  return { ref, onResize, hide: () => setPanelVisible(panel, false) };
}

export function IdeLayout({ children }: { children: ReactNode }) {
  const revision = useAppStore((state) => state.layoutRevision);
  return <LayoutGroups key={revision}>{children}</LayoutGroups>;
}

function LayoutGroups({ children }: { children: ReactNode }) {
  const horizontal = useDefaultLayout({ id: "dexforge.layout.main", storage: localStorage });
  const vertical = useDefaultLayout({ id: "dexforge.layout.vertical", storage: localStorage });
  const left = useSyncedPanel("left");
  const bottom = useSyncedPanel("bottom");

  return (
    <Group orientation="vertical" id="dexforge.layout.vertical" className="min-h-0 flex-1" {...vertical}>
      <Panel id="main" minSize={160}>
        <Group orientation="horizontal" id="dexforge.layout.main" className="h-full" {...horizontal}>
          <Panel id="left" panelRef={left.ref} onResize={left.onResize} defaultSize={260} minSize={180} maxSize="40%" collapsible collapsedSize={0}>
            <LeftSidebar onClose={left.hide} />
          </Panel>
          <Separator className="resize-handle w-px" />
          <Panel id="workspace" minSize={360}>
            <main className="h-full overflow-hidden bg-bg-primary">{children}</main>
          </Panel>
        </Group>
      </Panel>
      <Separator className="resize-handle h-px" />
      <Panel id="bottom" panelRef={bottom.ref} onResize={bottom.onResize} defaultSize={200} minSize={100} maxSize="70%" collapsible collapsedSize={0}>
        <BottomPanel onClose={bottom.hide} />
      </Panel>
    </Group>
  );
}
