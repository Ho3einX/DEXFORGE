import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import { LogsPanel } from "../../src/panels/LogsPanel";
import { TasksPanel } from "../../src/panels/TasksPanel";
import { useAppStore } from "../../src/stores/appStore";
import { fakeBackend, job, renderWithBackend, resetStore } from "./fixtures";

describe("TasksPanel", () => {
  beforeEach(resetStore);

  it("shows progress for running jobs and cancels through the backend", async () => {
    const running = job({ progress: 0.25 });
    useAppStore.getState().upsertJob(running);
    const backend = fakeBackend();
    renderWithBackend(<TasksPanel />, backend);
    expect(screen.getByRole("progressbar", { name: running.title })).toHaveAttribute("aria-valuenow", "25");
    await userEvent.click(screen.getByRole("button", { name: `Cancel ${running.title}` }));
    expect(backend.cancelJob).toHaveBeenCalledWith(running.id);
  });

  it("shows structured errors of failed jobs and no cancel button", () => {
    useAppStore.getState().upsertJob(
      job({ state: "failed", cancellable: false, error: { code: "tool_not_found", message: "tool `jadx` was not found" } }),
    );
    renderWithBackend(<TasksPanel />);
    expect(screen.getByText("tool_not_found: tool `jadx` was not found")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /cancel/i })).not.toBeInTheDocument();
  });

  it("updates live as job events arrive", () => {
    const running = job({ progress: 0.1 });
    useAppStore.getState().upsertJob(running);
    renderWithBackend(<TasksPanel />);
    act(() => useAppStore.getState().upsertJob({ ...running, state: "succeeded", progress: 1, finishedAt: Date.now() }));
    expect(screen.getByText("Done")).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("loads persisted history on demand", async () => {
    const backend = fakeBackend({ jobHistory: async () => [job({ state: "cancelled", title: "Old detection", cancellable: false })] });
    renderWithBackend(<TasksPanel />, backend);
    await userEvent.click(screen.getByRole("button", { name: /show history/i }));
    expect(await screen.findByText("Old detection")).toBeInTheDocument();
  });
});

describe("LogsPanel", () => {
  beforeEach(() => {
    resetStore();
    const now = Date.now();
    useAppStore.getState().setLogs([
      { sequence: 1, timestamp: now, level: "debug", target: "dexforge_engine::storage", message: "applied database migration" },
      { sequence: 2, timestamp: now, level: "info", target: "dexforge_engine::tool_manager", message: "tool available tool=jadx" },
      { sequence: 3, timestamp: now, level: "warn", target: "dexforge_engine::tool_manager", message: "tool missing tool=apktool" },
    ]);
  });

  it("filters by minimum level and text", async () => {
    renderWithBackend(<LogsPanel />);
    expect(screen.queryByText("applied database migration")).not.toBeInTheDocument();
    expect(screen.getByText("tool available tool=jadx")).toBeInTheDocument();
    await userEvent.selectOptions(screen.getByLabelText("Minimum log level"), "debug");
    expect(screen.getByText("applied database migration")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Filter logs"), "apktool");
    expect(screen.getByText("tool missing tool=apktool")).toBeInTheDocument();
    expect(screen.queryByText("tool available tool=jadx")).not.toBeInTheDocument();
  });

  it("appends streamed records and ignores duplicates", () => {
    renderWithBackend(<LogsPanel />);
    act(() => {
      const record = { sequence: 4, timestamp: Date.now(), level: "error" as const, target: "frontend", message: "boom" };
      useAppStore.getState().appendLog(record);
      useAppStore.getState().appendLog(record);
    });
    expect(screen.getAllByText("boom")).toHaveLength(1);
  });

  it("clears logs through the backend", async () => {
    const backend = fakeBackend();
    renderWithBackend(<LogsPanel />, backend);
    await userEvent.click(screen.getByRole("button", { name: /clear/i }));
    expect(backend.clearLogs).toHaveBeenCalled();
    expect(useAppStore.getState().logs).toHaveLength(0);
  });
});
