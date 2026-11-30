export const LATER_PHASE_LABEL = "Coming in a later phase";

export function PhaseTag() {
  return (
    <span
      className="ml-auto shrink-0 rounded border border-line px-1 text-[10px] uppercase tracking-wide text-fg-secondary"
      title={LATER_PHASE_LABEL}
    >
      Later
    </span>
  );
}
