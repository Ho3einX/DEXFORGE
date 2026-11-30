import { useEffect, useRef, useState } from "react";
import { ChevronRight } from "lucide-react";

import { useAppStore } from "../stores/appStore";
import { Logo } from "./Logo";
import { LATER_PHASE_LABEL } from "./PhaseTag";

export interface MenuItem {
  id: string;
  label: string;
  shortcut?: string;
  disabled?: boolean;
  laterPhase?: boolean;
  checked?: boolean;
  separatorBefore?: boolean;
  children?: MenuItem[];
  onSelect?: () => void;
}

export interface MenuDefinition {
  id: string;
  label: string;
  items: MenuItem[];
}

export function TopMenu({ menus }: { menus: MenuDefinition[] }) {
  const [open, setOpen] = useState<string | null>(null);
  const [submenu, setSubmenu] = useState<string | null>(null);
  const barRef = useRef<HTMLDivElement>(null);
  const info = useAppStore((state) => state.info);
  const project = useAppStore((state) => state.project);

  const choose = (menu: string | null) => {
    setOpen(menu);
    setSubmenu(null);
  };

  useEffect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (!barRef.current?.contains(event.target as Node)) choose(null);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") choose(null);
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", escape);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", escape);
    };
  }, [open]);

  return (
    <header className="flex h-8 shrink-0 items-center border-b border-line bg-bg-secondary px-2" ref={barRef}>
      <div className="mr-3 flex items-center gap-2">
        <Logo />
        <span className="text-[12px] font-semibold tracking-[0.12em]">DEXFORGE</span>
      </div>
      <nav className="flex items-center" role="menubar" aria-label="Main menu">
        {menus.map((menu) => (
          <div key={menu.id} className="relative">
            <button
              type="button"
              role="menuitem"
              aria-haspopup="menu"
              aria-expanded={open === menu.id}
              className={`rounded px-2 py-0.5 text-[12px] ${open === menu.id ? "bg-bg-panel text-fg-primary" : "text-fg-secondary hover:text-fg-primary"}`}
              onClick={() => choose(open === menu.id ? null : menu.id)}
              onMouseEnter={() => open && open !== menu.id && choose(menu.id)}
            >
              {menu.label}
            </button>
            {open === menu.id && (
              <div
                role="menu"
                aria-label={menu.label}
                className="absolute left-0 top-full z-50 mt-1 min-w-60 rounded border border-line bg-bg-panel py-1 shadow-lg shadow-black/40"
              >
                {menu.items.map((item) => {
                  const disabled = item.disabled || item.laterPhase || (item.children !== undefined && item.children.length === 0);
                  const expanded = item.children !== undefined && submenu === item.id;
                  return (
                    <div key={item.id} className="relative" onMouseEnter={() => setSubmenu(item.children ? item.id : null)}>
                      {item.separatorBefore && <div className="my-1 border-t border-line" />}
                      <button
                        type="button"
                        role="menuitem"
                        disabled={disabled}
                        aria-haspopup={item.children ? "menu" : undefined}
                        aria-expanded={item.children ? expanded : undefined}
                        title={item.laterPhase ? LATER_PHASE_LABEL : undefined}
                        className="flex w-full items-center gap-3 px-3 py-1 text-left text-[12px] text-fg-primary enabled:hover:bg-brand/30 disabled:text-fg-secondary/60"
                        onClick={() => {
                          if (item.children) {
                            setSubmenu(item.id);
                            return;
                          }
                          choose(null);
                          item.onSelect?.();
                        }}
                      >
                        <span className="w-3 text-brand-bright">{item.checked ? "✓" : ""}</span>
                        <span className="flex-1">{item.label}</span>
                        {item.laterPhase ? (
                          <span className="text-[10px] uppercase tracking-wide">Later phase</span>
                        ) : item.children ? (
                          <ChevronRight size={12} className="text-fg-secondary" />
                        ) : (
                          item.shortcut && <span className="text-[11px] text-fg-secondary">{item.shortcut}</span>
                        )}
                      </button>
                      {expanded && item.children && (
                        <div
                          role="menu"
                          aria-label={item.label}
                          className="absolute left-full top-0 z-50 ml-0.5 min-w-64 max-w-96 rounded border border-line bg-bg-panel py-1 shadow-lg shadow-black/40"
                        >
                          {item.children.map((child) => (
                            <button
                              key={child.id}
                              type="button"
                              role="menuitem"
                              disabled={child.disabled}
                              className="flex w-full items-center gap-3 px-3 py-1 text-left text-[12px] text-fg-primary enabled:hover:bg-brand/30 disabled:text-fg-secondary/60"
                              onClick={() => {
                                choose(null);
                                child.onSelect?.();
                              }}
                            >
                              <span className="truncate">{child.label}</span>
                              {child.shortcut && <span className="ml-auto truncate text-[11px] text-fg-secondary">{child.shortcut}</span>}
                            </button>
                          ))}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        ))}
      </nav>
      <div className="ml-auto flex items-center gap-1 text-[11px] text-fg-secondary">
        <span className="max-w-64 truncate">{project ? project.name : "No project open"}</span>
        <ChevronRight size={12} />
        <span>{info ? `v${info.version}` : "core offline"}</span>
      </div>
    </header>
  );
}
