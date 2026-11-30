import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

vi.mock("@monaco-editor/react", async () => {
  const React = await import("react");
  return {
    default: ({ value, onChange, options }: { value: string; onChange?: (value: string) => void; options?: { ariaLabel?: string } }) =>
      React.createElement("textarea", {
        "aria-label": options?.ariaLabel ?? "code editor",
        value,
        onChange: (event: { target: { value: string } }) => onChange?.(event.target.value),
      }),
    loader: { config: () => undefined },
  };
});

class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}

globalThis.ResizeObserver ??= ResizeObserverStub as unknown as typeof ResizeObserver;

afterEach(() => {
  cleanup();
  localStorage.clear();
});
