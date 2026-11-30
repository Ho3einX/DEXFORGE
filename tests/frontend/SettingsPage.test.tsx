import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import { SettingsPage } from "../../src/pages/SettingsPage";
import { useAppStore } from "../../src/stores/appStore";
import { BackendError } from "../../src/services/backend";
import { defaultSettings, fakeBackend, renderWithBackend, resetStore } from "./fixtures";

describe("SettingsPage", () => {
  beforeEach(() => {
    resetStore();
    useAppStore.setState({ settings: defaultSettings });
  });

  it("sends edited sections to the backend without touching tool paths", async () => {
    const backend = fakeBackend();
    renderWithBackend(<SettingsPage />, backend);
    const fontSize = screen.getByLabelText("Font size");
    await userEvent.clear(fontSize);
    await userEvent.type(fontSize, "16");
    await userEvent.type(screen.getByLabelText("Java home"), "C:\\Java\\jdk-17");
    await userEvent.click(screen.getByRole("button", { name: "Save changes" }));
    const patch = (backend.updateSettings as unknown as { mock: { calls: unknown[][] } }).mock.calls[0][0] as {
      editor: { fontSize: number };
      toolchain: { javaHome: string; toolPaths?: unknown };
    };
    expect(patch.editor.fontSize).toBe(16);
    expect(patch.toolchain.javaHome).toBe("C:\\Java\\jdk-17");
    expect(patch.toolchain.toolPaths).toBeUndefined();
  });

  it("shows validation errors returned by the settings manager", async () => {
    const backend = fakeBackend({
      updateSettings: async () => {
        throw new BackendError({ code: "invalid_setting", message: "invalid setting `editor.fontSize`: must be between 8 and 40" });
      },
    });
    renderWithBackend(<SettingsPage />, backend);
    const fontSize = screen.getByLabelText("Font size");
    await userEvent.clear(fontSize);
    await userEvent.type(fontSize, "99");
    await userEvent.click(screen.getByRole("button", { name: "Save changes" }));
    expect(await screen.findByRole("status")).toHaveTextContent("must be between 8 and 40");
  });

  it("asks for confirmation before resetting", async () => {
    const backend = fakeBackend();
    renderWithBackend(<SettingsPage />, backend);
    await userEvent.click(screen.getByRole("button", { name: "Reset to defaults" }));
    expect(backend.resetSettings).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Confirm reset" }));
    expect(backend.resetSettings).toHaveBeenCalledTimes(1);
  });

  it("rejects malformed JSON before it reaches the backend", async () => {
    const backend = fakeBackend();
    renderWithBackend(<SettingsPage />, backend);
    await userEvent.click(screen.getByRole("tab", { name: "settings.json" }));
    const editor = screen.getByLabelText("Settings JSON");
    await userEvent.clear(editor);
    await userEvent.type(editor, "not json");
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(await screen.findByText(/Invalid JSON/)).toBeInTheDocument();
    expect(backend.updateSettings).not.toHaveBeenCalled();
  });
});
