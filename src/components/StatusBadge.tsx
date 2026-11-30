import type { JobState, ToolState } from "../types/backend";

const TOOL_STYLES: Record<ToolState, { label: string; className: string }> = {
  available: { label: "Available", className: "text-success border-success/40 bg-success/10" },
  outdated: { label: "Outdated", className: "text-warning border-warning/40 bg-warning/10" },
  broken: { label: "Not working", className: "text-danger border-danger/40 bg-danger/10" },
  missing: { label: "Missing", className: "text-fg-secondary border-line bg-bg-primary" },
};

const JOB_STYLES: Record<JobState, { label: string; className: string }> = {
  queued: { label: "Queued", className: "text-fg-secondary border-line" },
  running: { label: "Running", className: "text-brand-bright border-brand/50 bg-brand/10" },
  succeeded: { label: "Done", className: "text-success border-success/40 bg-success/10" },
  failed: { label: "Failed", className: "text-danger border-danger/40 bg-danger/10" },
  cancelled: { label: "Cancelled", className: "text-warning border-warning/40 bg-warning/10" },
};

function Pill({ label, className }: { label: string; className: string }) {
  return (
    <span className={`inline-flex items-center rounded border px-1.5 py-px text-[11px] font-medium leading-4 ${className}`}>
      {label}
    </span>
  );
}

export function ToolStateBadge({ state }: { state: ToolState }) {
  return <Pill {...TOOL_STYLES[state]} />;
}

export function JobStateBadge({ state }: { state: JobState }) {
  return <Pill {...JOB_STYLES[state]} />;
}
