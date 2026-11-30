import { useEffect } from "react";

import { useAppStore, type DialogAction } from "../stores/appStore";

const TONE: Record<NonNullable<DialogAction["tone"]>, string> = {
  primary: "bg-brand text-white hover:bg-brand-bright",
  danger: "border border-danger/60 text-danger hover:bg-danger/10",
  neutral: "border border-line text-fg-secondary hover:text-fg-primary",
};

export function ConfirmDialog() {
  const dialog = useAppStore((state) => state.dialog);
  const answer = useAppStore((state) => state.answerDialog);

  useEffect(() => {
    if (!dialog) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") answer(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialog, answer]);

  if (!dialog) return null;
  return (
    <div className="fixed inset-0 z-[100] flex items-center justify-center bg-black/50">
      <div role="alertdialog" aria-modal="true" aria-labelledby="dialog-title" aria-describedby="dialog-message" className="w-[420px] rounded border border-line bg-bg-panel p-4 shadow-xl shadow-black/50">
        <h2 id="dialog-title" className="text-[13px] font-semibold">
          {dialog.title}
        </h2>
        <p id="dialog-message" className="mt-2 whitespace-pre-wrap break-words text-[12px] text-fg-secondary">
          {dialog.message}
        </p>
        <div className="mt-4 flex justify-end gap-2">
          {dialog.actions.map((action, index) => (
            <button
              key={action.id}
              type="button"
              autoFocus={index === 0}
              onClick={() => answer(action.id)}
              className={`rounded px-3 py-1 text-[12px] ${TONE[action.tone ?? "neutral"]}`}
            >
              {action.label}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
