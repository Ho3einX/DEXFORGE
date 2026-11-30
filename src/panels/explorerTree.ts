import type { FileNode, TreeGroup } from "../types/backend";

export const MAX_FILTER_MATCHES = 500;

export interface FilteredTree {
  groups: TreeGroup[];
  matches: number;
  truncated: boolean;
}

export function countFiles(nodes: FileNode[]): number {
  return nodes.reduce((total, node) => total + (node.isDir ? countFiles(node.children) : 1), 0);
}

export function filterTree(groups: TreeGroup[], query: string, limit = MAX_FILTER_MATCHES): FilteredTree {
  const needle = query.trim().toLowerCase();
  if (!needle) return { groups, matches: 0, truncated: false };
  let matches = 0;
  let truncated = false;

  const visit = (node: FileNode): FileNode | null => {
    if (!node.isDir) {
      if (!node.name.toLowerCase().includes(needle)) return null;
      if (matches >= limit) {
        truncated = true;
        return null;
      }
      matches += 1;
      return node;
    }
    const children = node.children.map(visit).filter((child): child is FileNode => child !== null);
    if (children.length === 0) return null;
    return { ...node, children };
  };

  const filtered = groups
    .map((group) => ({ ...group, nodes: group.nodes.map(visit).filter((node): node is FileNode => node !== null) }))
    .filter((group) => group.nodes.length > 0);
  return { groups: filtered, matches, truncated };
}

export function formatBytes(size: number): string {
  if (size < 1024) return `${size} B`;
  const units = ["KB", "MB", "GB"];
  let value = size / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(value >= 10 ? 0 : 1)} ${units[unit]}`;
}
