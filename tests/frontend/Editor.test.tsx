import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/App";
import { ConfirmDialog } from "../../src/components/ConfirmDialog";
import { ProjectPage } from "../../src/pages/ProjectPage";
import { SearchPanel } from "../../src/panels/SearchPanel";
import { BackendError } from "../../src/services/backend";
import { newTab, useAppStore } from "../../src/stores/appStore";
import type { FileContent } from "../../src/types/backend";
import { fakeBackend, project, renderWithBackend, resetStore } from "./fixtures";

const SMALI = "decoded/smali/com/Main.smali";
const JAVA = "java/sources/com/Main.java";

function file(path: string, content: string, partial: Partial<FileContent> = {}): FileContent {
  return {
    path,
    name: path.split("/").pop() ?? path,
    size: content.length,
    kind: "text",
    language: path.endsWith(".java") ? "java" : "smali",
    content,
    limit: 2097152,
    editable: !path.startsWith("java/"),
    ...partial,
  };
}

function openTabs(...files: FileContent[]) {
  useAppStore.setState({
    project: project(),
    screen: "project",
    tabs: files.map((loaded) => ({ ...newTab(loaded.path, loaded.name), file: loaded, content: loaded.content })),
    activeTab: files[0].path,
  });
}

function editorPage(backend = fakeBackend()) {
  return renderWithBackend(
    <>
      <ProjectPage />
      <ConfirmDialog />
    </>,
    backend,
  );
}

describe("Smali editor tabs", () => {
  beforeEach(resetStore);

  it("marks a tab dirty while its text differs from the saved file", async () => {
    openTabs(file(SMALI, ".class LMain;"));
    editorPage();
    const editor = screen.getByLabelText(SMALI);
    await userEvent.type(editor, "X");
    expect(useAppStore.getState().tabs[0].dirty).toBe(true);
    expect(screen.getByRole("tab", { name: /Main.smali/ })).toHaveTextContent("●");
    expect(screen.getByText("Modified")).toBeInTheDocument();

    await userEvent.type(editor, "{Backspace}");
    expect(useAppStore.getState().tabs[0].dirty).toBe(false);
    expect(screen.getByRole("tab", { name: /Main.smali/ })).not.toHaveTextContent("●");
  });

  it("saves with Ctrl+S, clears the dirty marker and shows smali diagnostics", async () => {
    const backend = fakeBackend({
      writeProjectFile: vi.fn(async () => project({ modifiedFiles: [SMALI] })),
      validateSmali: vi.fn(async (_id: string, path: string) => ({
        path,
        valid: false,
        diagnostics: [{ line: 2, column: 5, message: "mismatched input 'bogus-op'" }],
      })),
    });
    openTabs(file(SMALI, ".class LMain;"));
    editorPage(backend);
    await userEvent.type(screen.getByLabelText(SMALI), "\nbogus-op");
    await userEvent.keyboard("{Control>}s{/Control}");

    expect(backend.writeProjectFile).toHaveBeenCalledWith("tiny-1a2b3c4d", SMALI, ".class LMain;\nbogus-op");
    await waitFor(() => expect(useAppStore.getState().tabs[0].dirty).toBe(false));
    expect(useAppStore.getState().project?.modifiedFiles).toEqual([SMALI]);
    expect(backend.validateSmali).toHaveBeenCalledWith("tiny-1a2b3c4d", SMALI);
    expect(await screen.findByText(/1 smali error \(line 2\)/)).toBeInTheDocument();
    expect(useAppStore.getState().tabs[0].diagnostics[0].line).toBe(2);
  });

  it("keeps the tab dirty and shows the error when saving fails", async () => {
    const backend = fakeBackend({
      writeProjectFile: vi.fn(async () => {
        throw new BackendError({ code: "invalid_input", message: "baksmali is rewriting the project files" });
      }),
    });
    openTabs(file(SMALI, "a"));
    editorPage(backend);
    await userEvent.type(screen.getByLabelText(SMALI), "b");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Save failed: baksmali is rewriting the project files");
    expect(useAppStore.getState().tabs[0].dirty).toBe(true);
    expect(backend.validateSmali).not.toHaveBeenCalled();
  });

  it("reports that validation needs the smali tool instead of claiming success", async () => {
    const backend = fakeBackend({
      validateSmali: vi.fn(async () => {
        throw new BackendError({ code: "tool_not_found", message: "tool `smali` is not available" });
      }),
    });
    openTabs(file(SMALI, "a"));
    editorPage(backend);
    await userEvent.type(screen.getByLabelText(SMALI), "b");
    await userEvent.keyboard("{Control>}s{/Control}");
    expect(await screen.findByText(/Smali validation needs the smali assembler/)).toBeInTheDocument();
  });

  it("asks before closing a tab with unsaved changes", async () => {
    const backend = fakeBackend();
    openTabs(file(SMALI, "a"), file("decoded/smali/com/Helper.smali", "h"));
    editorPage(backend);
    await userEvent.type(screen.getByLabelText(SMALI), "b");

    await userEvent.click(screen.getByRole("button", { name: "Close Main.smali" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent("Main.smali has unsaved changes");
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(useAppStore.getState().tabs).toHaveLength(2);

    await userEvent.click(screen.getByRole("button", { name: "Close Main.smali" }));
    await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(useAppStore.getState().tabs).toHaveLength(1));
    expect(backend.writeProjectFile).toHaveBeenCalledWith("tiny-1a2b3c4d", SMALI, "ab");
  });

  it("closes a dirty tab without saving when the user discards", async () => {
    const backend = fakeBackend();
    openTabs(file(SMALI, "a"));
    editorPage(backend);
    await userEvent.type(screen.getByLabelText(SMALI), "b");
    await userEvent.click(screen.getByRole("button", { name: "Close Main.smali" }));
    await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Don't Save" }));
    await waitFor(() => expect(useAppStore.getState().tabs).toHaveLength(0));
    expect(backend.writeProjectFile).not.toHaveBeenCalled();
  });

  it("shows Java files read-only and explains that recompilation is out of scope", () => {
    openTabs(file(JAVA, "public class Main {}"));
    editorPage();
    expect(screen.getByRole("note")).toHaveTextContent("Read-only JADX output. Java recompilation is not part of the MVP");
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
  });
});

describe("Project close with unsaved changes", () => {
  beforeEach(resetStore);

  it("asks before closing the project and keeps it open on cancel", async () => {
    openTabs(file(SMALI, "a"));
    useAppStore.getState().editTab(SMALI, "changed");
    renderWithBackend(<App />, fakeBackend());
    await userEvent.click(screen.getByRole("menuitem", { name: "File" }));
    await userEvent.click(screen.getByRole("menuitem", { name: /Close Project/ }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent("1 file has unsaved changes (Main.smali)");
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(useAppStore.getState().project).not.toBeNull();

    await userEvent.click(screen.getByRole("menuitem", { name: "File" }));
    await userEvent.click(screen.getByRole("menuitem", { name: /Close Project/ }));
    await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Discard" }));
    await waitFor(() => expect(useAppStore.getState().project).toBeNull());
  });

  it("confirms before replacing saved edits when decoding again", async () => {
    const decodeProject = vi
      .fn()
      .mockRejectedValueOnce(
        new BackendError({
          code: "edits_would_be_lost",
          message: "1 saved edit(s) would be replaced: decoded/smali/com/Main.smali. Confirm to overwrite them",
        }),
      )
      .mockResolvedValueOnce("decode-2");
    const backend = fakeBackend({ decodeProject });
    useAppStore.setState({ project: project({ modifiedFiles: [SMALI] }), screen: "project" });
    renderWithBackend(<App />, backend);
    await userEvent.click(screen.getByRole("button", { name: /decode again/i }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent("decoded/smali/com/Main.smali");
    await userEvent.click(within(dialog).getByRole("button", { name: "Replace Edits" }));
    await waitFor(() => expect(decodeProject).toHaveBeenLastCalledWith("tiny-1a2b3c4d", true));
    expect(useAppStore.getState().decodeJobId).toBe("decode-2");
  });
});

describe("Search across Smali files", () => {
  beforeEach(resetStore);

  it("lists matches by file and opens a result at its line", async () => {
    const backend = fakeBackend({
      searchProject: vi.fn().mockResolvedValue({
        query: "greeting",
        caseSensitive: false,
        filesSearched: 12,
        truncated: false,
        matches: [
          { path: SMALI, line: 7, column: 5, preview: ".method public static greeting()Ljava/lang/String;" },
          { path: SMALI, line: 20, column: 30, preview: "invoke-static {}, LMain;->greeting()Ljava/lang/String;" },
          { path: "decoded/smali_classes2/Other.smali", line: 3, column: 1, preview: "greeting" },
        ],
      }),
      readProjectFile: vi.fn(async (_id: string, path: string) => file(path, "line\n".repeat(30))),
    });
    useAppStore.setState({ project: project(), screen: "project" });
    renderWithBackend(<SearchPanel />, backend);
    await userEvent.type(screen.getByRole("searchbox", { name: "Search Smali files" }), "greeting{Enter}");
    expect(backend.searchProject).toHaveBeenCalledWith("tiny-1a2b3c4d", "greeting", false);
    expect(await screen.findByText("3 matches in 2 files (12 searched)")).toBeInTheDocument();
    const results = screen.getByRole("list", { name: "Search results" });
    expect(within(results).getByText("decoded/smali_classes2/Other.smali")).toBeInTheDocument();

    await userEvent.click(within(results).getByRole("button", { name: /^20.*invoke-static/ }));
    await waitFor(() => expect(useAppStore.getState().tabs[0]?.file).not.toBeNull());
    const state = useAppStore.getState();
    expect(state.activeTab).toBe(SMALI);
    expect(state.tabs[0].reveal).toMatchObject({ line: 20, column: 30 });
  });

  it("toggles case sensitivity and reports empty and failed searches", async () => {
    const searchProject = vi
      .fn()
      .mockResolvedValueOnce({ query: "Nope", caseSensitive: true, filesSearched: 4, truncated: false, matches: [] })
      .mockRejectedValueOnce(new BackendError({ code: "invalid_input", message: "the search text is empty" }));
    const backend = fakeBackend({ searchProject });
    useAppStore.setState({ project: project(), screen: "project" });
    renderWithBackend(<SearchPanel />, backend);
    await userEvent.click(screen.getByRole("button", { name: "Match case" }));
    await userEvent.type(screen.getByRole("searchbox"), "Nope{Enter}");
    expect(searchProject).toHaveBeenCalledWith("tiny-1a2b3c4d", "Nope", true);
    expect(await screen.findByText('No matches for "Nope" in 4 Smali files')).toBeInTheDocument();
    await act(async () => {
      await userEvent.click(screen.getByRole("button", { name: "Search" }));
    });
    expect(await screen.findByRole("alert")).toHaveTextContent("the search text is empty");
  });
});
