import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { useAppStore } from "../../src/stores/appStore";
import { defaultSettings, fakeBackend, job, renderWithBackend, report, resetStore, tool } from "./fixtures";

describe("App shell", () => {
  beforeEach(resetStore);

  it("bootstraps from the backend and renders the welcome screen", async () => {
    const backend = fakeBackend({
      toolchainReport: async () => report([tool({ id: "java", name: "Java Runtime (JDK)", state: "available", version: "17.0.9" })]),
    });
    renderWithBackend(<App />, backend);
    expect(await screen.findByText("17.0.9")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "DEXFORGE" })).toBeInTheDocument();
    expect(backend.subscribe).toHaveBeenCalled();
  });

  it("enables Open APK and keeps unbuilt features as disabled later-phase items", async () => {
    renderWithBackend(<App />);
    for (const button of screen.getAllByRole("button", { name: /open apk/i })) expect(button).toBeEnabled();
    expect(screen.queryByLabelText("Inspector")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("menuitem", { name: "Build" }));
    const menu = screen.getByRole("menu", { name: "Build" });
    for (const item of within(menu).getAllByRole("menuitem")) expect(item).toBeDisabled();
  });

  it("applies backend events to the UI", async () => {
    const backend = fakeBackend();
    renderWithBackend(<App />, backend);
    await waitFor(() => expect(backend.recentLogs).toHaveBeenCalled());
    act(() => {
      backend.emit({ type: "jobUpdated", payload: job({ title: "Detect Android toolchain", progress: 0.5 }) });
      backend.emit({ type: "toolchainUpdated", payload: report([tool({ id: "zipalign", name: "zipalign", state: "broken" })]) });
      backend.emit({ type: "settingsChanged", payload: { ...defaultSettings, logging: { level: "debug" } } });
    });
    expect(screen.getAllByText(/Detect Android toolchain/).length).toBeGreaterThan(0);
    expect(useAppStore.getState().toolchain?.tools[0].state).toBe("broken");
    expect(useAppStore.getState().settings?.logging.level).toBe("debug");
  });

  it("toggles panels from the View menu and persists visibility", async () => {
    renderWithBackend(<App />);
    expect(screen.getByLabelText("Explorer")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("menuitem", { name: "View" }));
    await userEvent.click(screen.getByRole("menuitem", { name: /^✓?Explorer/ }));
    expect(useAppStore.getState().panels.left).toBe(false);
    expect(JSON.parse(localStorage.getItem("dexforge.panels.visibility") ?? "{}").left).toBe(false);
  });

  it("navigates to the toolchain and settings screens", async () => {
    renderWithBackend(<App />);
    await userEvent.click(within(screen.getByLabelText("Explorer")).getByRole("button", { name: /toolchain manager/i }));
    expect(useAppStore.getState().screen).toBe("toolchain");
    await userEvent.click(screen.getByRole("menuitem", { name: "File" }));
    await userEvent.click(screen.getByRole("menuitem", { name: /settings/i }));
    expect(await screen.findByRole("heading", { name: "Application Settings" })).toBeInTheDocument();
  });

  it("explains when the Rust core is not available", async () => {
    renderWithBackend(<App />, fakeBackend({ available: false }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/without the Rust core/);
  });
});
