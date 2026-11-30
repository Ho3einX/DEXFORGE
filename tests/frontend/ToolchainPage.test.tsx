import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import { ToolchainPage } from "../../src/pages/ToolchainPage";
import { useAppStore } from "../../src/stores/appStore";
import { defaultSettings, fakeBackend, job, renderWithBackend, report, resetStore, tool } from "./fixtures";

describe("ToolchainPage", () => {
  beforeEach(() => {
    resetStore();
    useAppStore.setState({
      settings: { ...defaultSettings, toolchain: { ...defaultSettings.toolchain, toolPaths: { apktool: "/opt/apktool.jar" } } },
      toolchain: report([
        tool({ id: "java", name: "Java Runtime (JDK)", state: "available", version: "17.0.9", path: "/jdk/bin/java", source: "javaHome" }),
        tool({ id: "jadx", name: "JADX", state: "missing", message: "JADX was not found in any configured location." }),
        tool({ id: "apktool", name: "Apktool", state: "outdated", version: "2.4.0", message: "Version 2.4.0 is older than the supported minimum 2.9.0." }),
      ]),
    });
  });

  it("shows live detection results with versions, paths and summary", () => {
    renderWithBackend(<ToolchainPage />);
    expect(screen.getByText(/1 available · 1 with problems · 1 missing/)).toBeInTheDocument();
    const java = screen.getByTestId("tool-java");
    expect(within(java).getByText("Available")).toBeInTheDocument();
    expect(within(java).getByText("17.0.9")).toBeInTheDocument();
    expect(within(java).getByText("/jdk/bin/java")).toBeInTheDocument();
  });

  it("gives install guidance for missing and outdated tools only", () => {
    renderWithBackend(<ToolchainPage />);
    expect(within(screen.getByTestId("tool-jadx")).getByText("Install JADX")).toBeInTheDocument();
    expect(within(screen.getByTestId("tool-apktool")).getByText(/older than the supported minimum/)).toBeInTheDocument();
    expect(within(screen.getByTestId("tool-java")).queryByText("Install Java Runtime (JDK)")).not.toBeInTheDocument();
  });

  it("starts a detection job from Re-detect", async () => {
    const backend = fakeBackend();
    renderWithBackend(<ToolchainPage />, backend);
    await userEvent.click(screen.getByRole("button", { name: /re-detect/i }));
    expect(backend.detectToolchain).toHaveBeenCalledTimes(1);
  });

  it("disables Re-detect while a detection job is running", () => {
    useAppStore.getState().upsertJob(job());
    renderWithBackend(<ToolchainPage />);
    expect(screen.getByRole("button", { name: /detecting/i })).toBeDisabled();
  });

  it("saves a custom tool path and re-runs detection", async () => {
    const backend = fakeBackend();
    renderWithBackend(<ToolchainPage />, backend);
    await userEvent.click(screen.getByRole("button", { name: "Set path for JADX" }));
    await userEvent.type(screen.getByLabelText("JADX path"), "/opt/jadx/lib/jadx-1.5.7-all.jar");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(backend.setToolPath).toHaveBeenCalledWith("jadx", "/opt/jadx/lib/jadx-1.5.7-all.jar");
    expect(backend.detectToolchain).toHaveBeenCalled();
  });

  it("clears a configured override", async () => {
    const backend = fakeBackend();
    renderWithBackend(<ToolchainPage />, backend);
    expect(screen.getByText("/opt/apktool.jar")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Clear path for Apktool" }));
    expect(backend.setToolPath).toHaveBeenCalledWith("apktool", null);
  });

  it("surfaces backend errors instead of hiding them", async () => {
    const backend = fakeBackend({
      setToolPath: async () => {
        throw new Error("path does not exist: /nope");
      },
    });
    renderWithBackend(<ToolchainPage />, backend);
    await userEvent.click(screen.getByRole("button", { name: "Set path for JADX" }));
    await userEvent.type(screen.getByLabelText("JADX path"), "/nope");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("path does not exist: /nope")).toBeInTheDocument();
  });

  it("shows probe details for the selected tool", async () => {
    renderWithBackend(<ToolchainPage />);
    await userEvent.click(screen.getByText("Apktool"));
    expect(useAppStore.getState().selectedTool).toBe("apktool");
    expect(screen.getByLabelText("Apktool details")).toBeInTheDocument();
  });
});
