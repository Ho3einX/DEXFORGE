import { useEffect, useState } from "react";
import { History, Square } from "lucide-react";

import { JobStateBadge } from "../components/StatusBadge";
import { errorMessage } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { isJobActive, sortedJobs, useAppStore } from "../stores/appStore";
import type { JobSnapshot } from "../types/backend";

function duration(job: JobSnapshot) {
  if (!job.startedAt) return "";
  const end = job.finishedAt ?? Date.now();
  const ms = Math.max(0, end - job.startedAt);
  return ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`;
}

function JobRow({ job, onCancel }: { job: JobSnapshot; onCancel?: (id: string) => void }) {
  const active = isJobActive(job);
  const percent = job.progress === null ? null : Math.round(job.progress * 100);
  return (
    <li className="grid grid-cols-[1fr_auto] items-center gap-x-3 border-b border-line/60 px-3 py-1.5" data-testid="job-row">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <JobStateBadge state={job.state} />
          <span className="truncate text-[12px]">{job.title}</span>
          <span className="text-[11px] text-fg-secondary">{duration(job)}</span>
        </div>
        {active && (
          <div className="mt-1 h-1 overflow-hidden rounded bg-bg-primary" role="progressbar" aria-valuenow={percent ?? undefined} aria-valuemin={0} aria-valuemax={100} aria-label={job.title}>
            <div className={`h-full bg-brand ${percent === null ? "w-1/3 animate-pulse" : ""}`} style={percent === null ? undefined : { width: `${percent}%` }} />
          </div>
        )}
        {(job.error || job.message) && (
          <div className={`selectable mt-0.5 truncate text-[11px] ${job.error ? "text-danger" : "text-fg-secondary"}`}>
            {job.error ? `${job.error.code}: ${job.error.message}` : job.message}
          </div>
        )}
      </div>
      {onCancel && active && job.cancellable && (
        <button type="button" className="btn py-0.5" onClick={() => onCancel(job.id)} aria-label={`Cancel ${job.title}`}>
          <Square size={11} /> Cancel
        </button>
      )}
    </li>
  );
}

export function TasksPanel() {
  const backend = useBackend();
  const jobs = useAppStore((state) => state.jobs);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [history, setHistory] = useState<JobSnapshot[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const list = sortedJobs(jobs);

  const cancel = async (id: string) => {
    try {
      await backend.cancelJob(id);
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const finishedCount = list.filter((job) => !isJobActive(job)).length;

  useEffect(() => {
    if (!historyOpen) return;
    let stale = false;
    backend
      .jobHistory(200)
      .then((entries) => {
        if (!stale) setHistory(entries);
      })
      .catch((failure: unknown) => {
        if (!stale) setError(errorMessage(failure));
      });
    return () => {
      stale = true;
    };
  }, [backend, finishedCount, historyOpen]);

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-8 shrink-0 items-center gap-2 border-b border-line px-2 text-[11px] text-fg-secondary">
        <span>{list.filter(isJobActive).length} running</span>
        <span>{list.length} this session</span>
        {error && <span className="text-danger">{error}</span>}
        <button
          type="button"
          className="btn ml-auto py-0.5"
          disabled={!backend.available}
          onClick={() => {
            setHistory(null);
            setHistoryOpen(!historyOpen);
          }}
        >
          <History size={12} /> {historyOpen ? "Hide history" : "Show history"}
        </button>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {list.length === 0 ? (
          <p className="px-3 py-2 text-[12px] text-fg-secondary">No background tasks in this session.</p>
        ) : (
          <ul aria-label="Session tasks">
            {list.map((job) => (
              <JobRow key={job.id} job={job} onCancel={cancel} />
            ))}
          </ul>
        )}
        {historyOpen && (
          <div>
            <div className="border-y border-line bg-bg-secondary px-3 py-1 text-[10px] uppercase tracking-wider text-fg-secondary">
              Persisted history
            </div>
            {history === null ? (
              <p className="px-3 py-2 text-[12px] text-fg-secondary">Loading history…</p>
            ) : history.length === 0 ? (
              <p className="px-3 py-2 text-[12px] text-fg-secondary">No finished tasks recorded yet.</p>
            ) : (
              <ul aria-label="Task history">
                {history.map((job) => (
                  <JobRow key={`history-${job.id}`} job={job} />
                ))}
              </ul>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
