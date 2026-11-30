import { useMemo } from "react";

import { disposeModel } from "../editors/models";
import { BackendError, errorMessage, type BackendClient } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { CANCEL_ACTION, dirtyTabs, useAppStore } from "../stores/appStore";
import type { SearchMatch } from "../types/backend";

const store = useAppStore.getState;

export async function validateTab(backend: BackendClient, path: string) {
  const project = store().project;
  if (!project || !path.endsWith(".smali")) return;
  store().updateTab(path, { validation: "running", validationMessage: null });
  try {
    const result = await backend.validateSmali(project.id, path);
    store().updateTab(path, {
      validation: result.valid ? "valid" : "invalid",
      diagnostics: result.diagnostics,
      validationMessage: null,
    });
  } catch (error) {
    const unavailable = error instanceof BackendError && error.code === "tool_not_found";
    store().updateTab(path, {
      validation: "unavailable",
      diagnostics: [],
      validationMessage: unavailable ? "Smali validation needs the smali assembler; see Tools > Toolchain Manager." : errorMessage(error),
    });
  }
}

export async function saveTab(backend: BackendClient, path: string): Promise<boolean> {
  const project = store().project;
  const tab = store().tabs.find((candidate) => candidate.path === path);
  if (!project || !tab || !tab.dirty) return true;
  if (!tab.file?.editable || tab.content === null) {
    store().updateTab(path, { saveError: "This file is read-only." });
    return false;
  }
  const content = tab.content;
  store().updateTab(path, { saving: true, saveError: null });
  try {
    const updated = await backend.writeProjectFile(project.id, path, content);
    store().markSaved(path, content);
    if (store().project?.id === updated.id) store().setProject(updated);
  } catch (error) {
    store().updateTab(path, { saving: false, saveError: errorMessage(error) });
    return false;
  }
  void validateTab(backend, path);
  return true;
}

export async function saveAll(backend: BackendClient): Promise<boolean> {
  let ok = true;
  for (const tab of dirtyTabs(store().tabs)) {
    ok = (await saveTab(backend, tab.path)) && ok;
  }
  return ok;
}

export async function confirmUnsaved(backend: BackendClient, reason: string): Promise<boolean> {
  const dirty = dirtyTabs(store().tabs);
  if (dirty.length === 0) return true;
  const names = dirty.map((tab) => tab.name).join(", ");
  const choice = await store().ask({
    title: "Unsaved changes",
    message: `${dirty.length === 1 ? "1 file has" : `${dirty.length} files have`} unsaved changes (${names}). Save before you ${reason}?`,
    actions: [
      { id: "save", label: "Save All", tone: "primary" },
      { id: "discard", label: "Discard", tone: "danger" },
      CANCEL_ACTION,
    ],
  });
  if (choice === "save") return saveAll(backend);
  if (choice === "discard") {
    for (const tab of dirty) store().revertTab(tab.path);
    return true;
  }
  return false;
}

export function closeTabNow(path: string) {
  store().closeTab(path);
  disposeModel(path);
}

export async function requestCloseTab(backend: BackendClient, path: string): Promise<boolean> {
  const tab = store().tabs.find((candidate) => candidate.path === path);
  if (!tab) return true;
  if (tab.dirty) {
    const choice = await store().ask({
      title: "Unsaved changes",
      message: `${tab.name} has unsaved changes. Save them before closing?`,
      actions: [
        { id: "save", label: "Save", tone: "primary" },
        { id: "discard", label: "Don't Save", tone: "danger" },
        CANCEL_ACTION,
      ],
    });
    if (choice === "save") {
      if (!(await saveTab(backend, path))) return false;
    } else if (choice !== "discard") {
      return false;
    }
  }
  closeTabNow(path);
  return true;
}

export async function requestCloseProject(backend: BackendClient): Promise<boolean> {
  if (!(await confirmUnsaved(backend, "close the project"))) return false;
  for (const tab of store().tabs) disposeModel(tab.path);
  store().closeProject();
  return true;
}

export async function runSearch(backend: BackendClient) {
  const project = store().project;
  const { query, caseSensitive } = store().search;
  if (!project || !query.trim()) return;
  store().updateSearch({ running: true, error: null });
  try {
    const results = await backend.searchProject(project.id, query, caseSensitive);
    store().updateSearch({ running: false, results });
  } catch (error) {
    store().updateSearch({ running: false, results: null, error: errorMessage(error) });
  }
}

export async function loadTab(backend: BackendClient, path: string) {
  const project = store().project;
  if (!project) return;
  try {
    const file = await backend.readProjectFile(project.id, path);
    store().updateTab(path, { file, error: null, content: file.content, dirty: false, diagnostics: [], validation: "idle" });
  } catch (error) {
    store().updateTab(path, { error: errorMessage(error) });
  }
}

export async function reloadCleanTabs(backend: BackendClient, prefix: string) {
  const tabs = store().tabs.filter((tab) => tab.path.startsWith(prefix) && !tab.dirty);
  await Promise.all(tabs.map((tab) => loadTab(backend, tab.path)));
}

export async function openMatch(backend: BackendClient, match: SearchMatch) {
  const existing = store().tabs.find((tab) => tab.path === match.path);
  store().openTab(match.path, match.path.split("/").pop() ?? match.path, { line: match.line, column: match.column });
  if (!existing?.file) await loadTab(backend, match.path);
}

export function useEditorActions() {
  const backend = useBackend();
  return useMemo(
    () => ({
      save: (path: string) => saveTab(backend, path),
      saveActive: () => saveTab(backend, store().activeTab),
      saveAll: () => saveAll(backend),
      closeTab: (path: string) => requestCloseTab(backend, path),
      closeProject: () => requestCloseProject(backend),
      confirmUnsaved: (reason: string) => confirmUnsaved(backend, reason),
      search: () => runSearch(backend),
      openMatch: (match: SearchMatch) => openMatch(backend, match),
    }),
    [backend],
  );
}
