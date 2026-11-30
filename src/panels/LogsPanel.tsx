import { useEffect, useMemo, useRef, useState } from "react";
import { Trash2 } from "lucide-react";

import { errorMessage } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { useAppStore } from "../stores/appStore";
import type { LogLevel } from "../types/backend";

const LEVEL_ORDER: Record<LogLevel, number> = { trace: 0, debug: 1, info: 2, warn: 3, error: 4 };
const LEVEL_CLASS: Record<LogLevel, string> = {
  trace: "text-fg-secondary/70",
  debug: "text-fg-secondary",
  info: "text-brand-bright",
  warn: "text-warning",
  error: "text-danger",
};

function formatTime(timestamp: number) {
  const date = new Date(timestamp);
  return `${date.toLocaleTimeString([], { hour12: false })}.${String(date.getMilliseconds()).padStart(3, "0")}`;
}

export function LogsPanel() {
  const backend = useBackend();
  const logs = useAppStore((state) => state.logs);
  const clear = useAppStore((state) => state.clearLogs);
  const [minimum, setMinimum] = useState<LogLevel>("info");
  const [query, setQuery] = useState("");
  const [follow, setFollow] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const scroller = useRef<HTMLDivElement>(null);

  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return logs.filter(
      (record) =>
        LEVEL_ORDER[record.level] >= LEVEL_ORDER[minimum] &&
        (!needle || record.message.toLowerCase().includes(needle) || record.target.toLowerCase().includes(needle)),
    );
  }, [logs, minimum, query]);

  useEffect(() => {
    if (follow && scroller.current) scroller.current.scrollTop = scroller.current.scrollHeight;
  }, [visible, follow]);

  const clearAll = async () => {
    try {
      await backend.clearLogs();
      clear();
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-8 shrink-0 items-center gap-2 border-b border-line px-2">
        <select
          aria-label="Minimum log level"
          className="field w-24 py-0.5"
          value={minimum}
          onChange={(event) => setMinimum(event.target.value as LogLevel)}
        >
          {(Object.keys(LEVEL_ORDER) as LogLevel[]).map((level) => (
            <option key={level} value={level}>
              {level}
            </option>
          ))}
        </select>
        <input
          aria-label="Filter logs"
          className="field max-w-72 py-0.5"
          placeholder="Filter messages"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <label className="flex items-center gap-1 text-[11px] text-fg-secondary">
          <input type="checkbox" checked={follow} onChange={(event) => setFollow(event.target.checked)} /> Follow
        </label>
        <span className="text-[11px] text-fg-secondary">
          {visible.length} of {logs.length}
        </span>
        {error && <span className="text-[11px] text-danger">{error}</span>}
        <button type="button" className="btn ml-auto py-0.5" onClick={clearAll} disabled={!backend.available}>
          <Trash2 size={12} /> Clear
        </button>
      </div>
      <div ref={scroller} className="selectable min-h-0 flex-1 overflow-auto bg-bg-primary px-2 py-1 font-mono text-[11px] leading-[18px]" role="log">
        {visible.length === 0 ? (
          <div className="py-2 text-fg-secondary">{logs.length === 0 ? "No log entries yet." : "No entries match the filter."}</div>
        ) : (
          visible.map((record) => (
            <div key={record.sequence} className="flex gap-2 whitespace-pre-wrap" data-level={record.level}>
              <span className="shrink-0 text-fg-secondary/70">{formatTime(record.timestamp)}</span>
              <span className={`w-11 shrink-0 uppercase ${LEVEL_CLASS[record.level]}`}>{record.level}</span>
              <span className="shrink-0 text-fg-secondary">{record.target}</span>
              <span className="break-all text-fg-primary">{record.message}</span>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
