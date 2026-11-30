import type { ReactNode } from "react";
import { X } from "lucide-react";

export function PanelHeader({ title, onClose, actions }: { title: string; onClose?: () => void; actions?: ReactNode }) {
  return (
    <div className="flex h-7 shrink-0 items-center gap-1 border-b border-line px-2">
      <span className="text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">{title}</span>
      <div className="ml-auto flex items-center gap-1">
        {actions}
        {onClose && (
          <button
            type="button"
            aria-label={`Hide ${title}`}
            className="rounded p-0.5 text-fg-secondary hover:bg-bg-panel hover:text-fg-primary"
            onClick={onClose}
          >
            <X size={13} />
          </button>
        )}
      </div>
    </div>
  );
}
