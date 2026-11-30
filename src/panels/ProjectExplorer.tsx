import { useMemo, useState } from "react";
import { ChevronDown, ChevronRight, File, FileArchive, Folder, Info, Search } from "lucide-react";

import { useProjectActions } from "../hooks/useProjectActions";
import { INFO_TAB, useAppStore } from "../stores/appStore";
import type { FileNode, TreeGroup } from "../types/backend";
import { countFiles, filterTree } from "./explorerTree";

const INDENT = 12;

interface TreeRowsProps {
  nodes: FileNode[];
  depth: number;
  expanded: Set<string>;
  forceOpen: boolean;
  activePath: string;
  onToggle(path: string): void;
  onOpen(node: FileNode): void;
}

function TreeRows({ nodes, depth, expanded, forceOpen, activePath, onToggle, onOpen }: TreeRowsProps) {
  return (
    <ul role="group">
      {nodes.map((node) => {
        const open = node.isDir && (forceOpen || expanded.has(node.path));
        return (
          <li key={node.path} role="treeitem" aria-expanded={node.isDir ? open : undefined} aria-selected={node.path === activePath}>
            <button
              type="button"
              title={node.path}
              className={`flex w-full items-center gap-1 py-[2px] pr-2 text-left text-[12px] hover:bg-bg-panel ${
                node.path === activePath ? "bg-brand/20 text-fg-primary" : "text-fg-secondary"
              }`}
              style={{ paddingLeft: 8 + depth * INDENT }}
              onClick={() => (node.isDir ? onToggle(node.path) : onOpen(node))}
            >
              {node.isDir ? (
                <>
                  {open ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
                  <Folder size={13} className="shrink-0 text-brand-bright" />
                </>
              ) : (
                <File size={13} className="ml-3 shrink-0" />
              )}
              <span className="truncate">{node.name}</span>
            </button>
            {open && (
              <TreeRows
                nodes={node.children}
                depth={depth + 1}
                expanded={expanded}
                forceOpen={forceOpen}
                activePath={activePath}
                onToggle={onToggle}
                onOpen={onOpen}
              />
            )}
          </li>
        );
      })}
    </ul>
  );
}

function emptyLabel(group: TreeGroup, decoded: boolean) {
  if (!decoded && group.id !== "original") return "Not decoded yet";
  return "Empty";
}

export function ProjectExplorer() {
  const project = useAppStore((state) => state.project);
  const tree = useAppStore((state) => state.tree);
  const treeError = useAppStore((state) => state.treeError);
  const activeTab = useAppStore((state) => state.activeTab);
  const setActiveTab = useAppStore((state) => state.setActiveTab);
  const { openApk, openFile, available } = useProjectActions();
  const [query, setQuery] = useState("");
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set(["group:manifest"]));

  const filtered = useMemo(() => filterTree(tree ?? [], query), [tree, query]);
  const filtering = query.trim().length > 0;

  if (!project) {
    return (
      <div className="px-3 pb-2">
        <p className="text-[12px] text-fg-secondary">No APK open.</p>
        <button
          type="button"
          disabled={!available}
          onClick={() => void openApk()}
          className="mt-1 flex w-full items-center gap-2 rounded py-1 text-left text-[12px] text-brand-bright enabled:hover:bg-bg-panel disabled:text-fg-secondary/60"
        >
          <FileArchive size={14} /> Open APK…
        </button>
      </div>
    );
  }

  const toggle = (path: string) =>
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });

  return (
    <div className="pb-2" aria-label="Project files">
      <button
        type="button"
        onClick={() => setActiveTab(INFO_TAB)}
        className={`flex w-full items-center gap-2 px-3 py-1 text-left text-[12px] hover:bg-bg-panel ${
          activeTab === INFO_TAB ? "text-fg-primary" : "text-fg-secondary"
        }`}
      >
        <Info size={13} className="text-brand-bright" />
        <span className="truncate font-medium">{project.name}</span>
      </button>
      <label className="mx-2 my-1 flex items-center gap-1 rounded border border-line bg-bg-primary px-2">
        <Search size={12} className="text-fg-secondary" />
        <input
          type="search"
          aria-label="Filter files"
          placeholder="Filter by name"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          className="w-full bg-transparent py-0.5 text-[12px] outline-none placeholder:text-fg-secondary/60"
        />
      </label>
      {treeError && <p role="status" className="px-3 py-1 text-[12px] text-danger">{treeError}</p>}
      {!tree && !treeError && <p className="px-3 py-1 text-[12px] text-fg-secondary">Loading files…</p>}
      {filtering && (
        <p className="px-3 py-0.5 text-[11px] text-fg-secondary">
          {filtered.matches === 0 ? "No matching files" : `${filtered.matches} matching files`}
          {filtered.truncated && ` (first ${filtered.matches} shown)`}
        </p>
      )}
      <ul role="tree" aria-label="Project tree">
        {filtered.groups.map((group) => {
          const key = `group:${group.id}`;
          const open = filtering || expanded.has(key);
          const files = countFiles(group.nodes);
          return (
            <li key={group.id} role="treeitem" aria-expanded={open} aria-selected={false}>
              <button
                type="button"
                onClick={() => toggle(key)}
                className="flex w-full items-center gap-1 px-2 py-[3px] text-left text-[11px] font-semibold uppercase tracking-wider text-fg-secondary hover:text-fg-primary"
              >
                {open ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
                <span>{group.label}</span>
                <span className="ml-auto font-normal normal-case tracking-normal text-fg-secondary/70">{files}</span>
              </button>
              {open &&
                (group.nodes.length === 0 ? (
                  <p className="py-0.5 pl-7 text-[11px] italic text-fg-secondary/70">{emptyLabel(group, project.decodedAt !== null)}</p>
                ) : (
                  <TreeRows
                    nodes={group.nodes}
                    depth={1}
                    expanded={expanded}
                    forceOpen={filtering}
                    activePath={activeTab}
                    onToggle={toggle}
                    onOpen={(node) => void openFile(node)}
                  />
                ))}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
