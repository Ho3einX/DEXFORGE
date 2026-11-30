import { useMemo } from "react";
import { CaseSensitive, Loader2, Search } from "lucide-react";

import { useEditorActions } from "../hooks/useEditorActions";
import { useAppStore } from "../stores/appStore";
import type { SearchMatch } from "../types/backend";

function groupByFile(matches: SearchMatch[]): [string, SearchMatch[]][] {
  const groups = new Map<string, SearchMatch[]>();
  for (const match of matches) {
    const list = groups.get(match.path) ?? [];
    list.push(match);
    groups.set(match.path, list);
  }
  return [...groups.entries()];
}

export function SearchPanel() {
  const project = useAppStore((state) => state.project);
  const search = useAppStore((state) => state.search);
  const updateSearch = useAppStore((state) => state.updateSearch);
  const { search: runSearch, openMatch } = useEditorActions();
  const grouped = useMemo(() => groupByFile(search.results?.matches ?? []), [search.results]);

  if (!project) return <p className="p-3 text-[12px] text-fg-secondary">Open an APK to search its Smali files.</p>;

  const results = search.results;
  return (
    <div className="flex h-full flex-col">
      <form
        role="search"
        className="flex shrink-0 items-center gap-1 border-b border-line px-2 py-1"
        onSubmit={(event) => {
          event.preventDefault();
          void runSearch();
        }}
      >
        <label className="flex flex-1 items-center gap-1 rounded border border-line bg-bg-primary px-2">
          <Search size={12} className="text-fg-secondary" />
          <input
            type="search"
            aria-label="Search Smali files"
            placeholder="Search text in all Smali files"
            value={search.query}
            onChange={(event) => updateSearch({ query: event.target.value })}
            className="w-full bg-transparent py-0.5 text-[12px] outline-none placeholder:text-fg-secondary/60"
          />
        </label>
        <button
          type="button"
          aria-pressed={search.caseSensitive}
          title="Match case"
          onClick={() => updateSearch({ caseSensitive: !search.caseSensitive })}
          className={`rounded p-1 ${search.caseSensitive ? "bg-brand/30 text-fg-primary" : "text-fg-secondary hover:text-fg-primary"}`}
        >
          <CaseSensitive size={14} />
        </button>
        <button
          type="submit"
          disabled={search.running || !search.query.trim()}
          className="rounded px-2 py-0.5 text-[12px] text-brand-bright enabled:hover:bg-bg-panel disabled:text-fg-secondary/60"
        >
          Search
        </button>
      </form>
      <div className="min-h-0 flex-1 overflow-auto py-1 text-[12px]">
        {search.running && (
          <p role="status" className="flex items-center gap-1 px-3 text-fg-secondary">
            <Loader2 size={12} className="animate-spin" /> Searching…
          </p>
        )}
        {search.error && (
          <p role="alert" className="px-3 text-danger">
            {search.error}
          </p>
        )}
        {results && !search.running && (
          <p role="status" className="px-3 pb-1 text-[11px] text-fg-secondary">
            {results.matches.length === 0
              ? `No matches for "${results.query}" in ${results.filesSearched} Smali files`
              : `${results.matches.length} matches in ${grouped.length} files (${results.filesSearched} searched)`}
            {results.truncated && `, stopped at the first ${results.matches.length}`}
          </p>
        )}
        <ul aria-label="Search results">
          {grouped.map(([path, matches]) => (
            <li key={path}>
              <div className="truncate px-3 pt-1 text-[11px] font-medium text-fg-primary" title={path}>
                {path}
              </div>
              <ul>
                {matches.map((match) => (
                  <li key={`${match.line}:${match.column}`}>
                    <button
                      type="button"
                      onClick={() => void openMatch(match)}
                      className="flex w-full gap-2 py-[1px] pl-6 pr-3 text-left font-mono text-[11px] text-fg-secondary hover:bg-bg-panel hover:text-fg-primary"
                    >
                      <span className="w-10 shrink-0 text-right text-fg-secondary/70">{match.line}</span>
                      <span className="truncate">{match.preview}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
