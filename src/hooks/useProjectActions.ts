import { useMemo } from "react";

import { disposeModel } from "../editors/models";
import { BackendError, errorMessage, type BackendClient } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { CANCEL_ACTION, useAppStore } from "../stores/appStore";
import type { FileNode } from "../types/backend";
import { confirmUnsaved, loadTab } from "./useEditorActions";

export const DECODE_JOB_KIND = "project.decode";
export const DISASSEMBLE_JOB_KIND = "project.disassemble";
export const JAVA_JOB_KIND = "project.java";

const store = useAppStore.getState;

export async function refreshTree(backend: BackendClient, id: string) {
  try {
    const tree = await backend.projectTree(id);
    if (store().project?.id === id) store().setTree(tree);
  } catch (error) {
    if (store().project?.id === id) store().setTree(null, errorMessage(error));
  }
}

export async function refreshRecent(backend: BackendClient) {
  try {
    store().setRecent(await backend.recentProjects());
  } catch (error) {
    store().setProjectError(`Recent projects could not be loaded: ${errorMessage(error)}`);
  }
}

async function withEditsConfirmed(start: (overwriteEdits: boolean) => Promise<string>, what: string): Promise<string | null> {
  try {
    return await start(false);
  } catch (error) {
    if (!(error instanceof BackendError) || error.code !== "edits_would_be_lost") throw error;
    const choice = await store().ask({
      title: "Replace saved edits?",
      message: `${error.message.replace(/\. Confirm to overwrite them$/, "")}. ${what} replaces them with freshly generated files.`,
      actions: [{ id: "overwrite", label: "Replace Edits", tone: "danger" }, CANCEL_ACTION],
    });
    if (choice !== "overwrite") return null;
    return start(true);
  }
}

function disposeTabs() {
  for (const tab of store().tabs) disposeModel(tab.path);
}

export function useProjectActions() {
  const backend = useBackend();

  return useMemo(() => {
    const fail = (action: string, error: unknown) => store().setProjectError(`${action}: ${errorMessage(error)}`);

    const openApk = async () => {
      let path: string | null;
      try {
        path = await backend.pickPath({
          directory: false,
          title: "Open APK",
          filters: [{ name: "Android package", extensions: ["apk"] }],
        });
      } catch (error) {
        fail("The file dialog could not be opened", error);
        return;
      }
      if (!path) return;
      if (!(await confirmUnsaved(backend, "open another APK"))) return;
      try {
        store().setProjectError(null);
        disposeTabs();
        const imported = await backend.importApk(path);
        store().setProject(imported.project);
        store().setDecodeJob(imported.decodeJob);
        await Promise.all([refreshTree(backend, imported.project.id), refreshRecent(backend)]);
      } catch (error) {
        fail("The APK could not be imported", error);
      }
    };

    const openRecent = async (id: string) => {
      if (store().project?.id !== id && !(await confirmUnsaved(backend, "open another project"))) return;
      try {
        store().setProjectError(null);
        if (store().project?.id !== id) disposeTabs();
        const project = await backend.openProject(id);
        store().setProject(project);
        store().openScreen("project");
        await Promise.all([refreshTree(backend, project.id), refreshRecent(backend)]);
      } catch (error) {
        fail("The project could not be opened", error);
        await refreshRecent(backend);
      }
    };

    const removeRecent = async (id: string) => {
      try {
        await backend.removeRecentProject(id);
      } catch (error) {
        fail("The project could not be removed from the list", error);
      }
      await refreshRecent(backend);
    };

    const decode = async () => {
      const project = store().project;
      if (!project) return;
      if (!(await confirmUnsaved(backend, "decode the APK again"))) return;
      try {
        store().setProjectError(null);
        const job = await withEditsConfirmed((overwrite) => backend.decodeProject(project.id, overwrite), "Decoding again");
        if (job) store().setDecodeJob(job);
      } catch (error) {
        fail("Apktool could not be started", error);
      }
    };

    const disassemble = async (dex: string | null = null) => {
      const project = store().project;
      if (!project) return;
      if (!(await confirmUnsaved(backend, "regenerate the Smali files"))) return;
      try {
        store().setProjectError(null);
        const job = await withEditsConfirmed(
          (overwrite) => backend.disassembleProject(project.id, dex, overwrite),
          "Disassembling with baksmali",
        );
        if (job) store().setDisassembleJob(job);
      } catch (error) {
        fail("baksmali could not be started", error);
      }
    };

    const decompileJava = async (force = false) => {
      const project = store().project;
      if (!project) return;
      try {
        store().setProjectError(null);
        const job = await backend.decompileJava(project.id, force);
        store().setJavaJob(job);
        if (!job) await refreshTree(backend, project.id);
      } catch (error) {
        fail("JADX could not be started", error);
      }
    };

    const cancelJob = async (id: string | null) => {
      if (!id) return;
      try {
        await backend.cancelJob(id);
      } catch (error) {
        fail("The job could not be cancelled", error);
      }
    };

    const cancelDecode = async () => {
      const id = store().decodeJobId;
      if (!id) return;
      try {
        await backend.cancelJob(id);
      } catch (error) {
        fail("The decode job could not be cancelled", error);
      }
    };

    const openFile = async (node: FileNode) => {
      const project = store().project;
      if (!project || node.isDir) return;
      const existing = store().tabs.find((tab) => tab.path === node.path);
      store().openTab(node.path, node.name);
      if (existing?.file) return;
      await loadTab(backend, node.path);
    };

    return {
      openApk,
      openRecent,
      removeRecent,
      decode,
      cancelDecode,
      disassemble,
      decompileJava,
      cancelJob,
      openFile,
      available: backend.available,
    };
  }, [backend]);
}
