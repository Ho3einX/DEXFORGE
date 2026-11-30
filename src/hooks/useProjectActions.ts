import { useMemo } from "react";

import { errorMessage, type BackendClient } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { useAppStore } from "../stores/appStore";
import type { FileNode } from "../types/backend";

export const DECODE_JOB_KIND = "project.decode";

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
      try {
        store().setProjectError(null);
        const imported = await backend.importApk(path);
        store().setProject(imported.project);
        store().setDecodeJob(imported.decodeJob);
        await Promise.all([refreshTree(backend, imported.project.id), refreshRecent(backend)]);
      } catch (error) {
        fail("The APK could not be imported", error);
      }
    };

    const openRecent = async (id: string) => {
      try {
        store().setProjectError(null);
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
      try {
        store().setProjectError(null);
        store().setDecodeJob(await backend.decodeProject(project.id));
      } catch (error) {
        fail("Apktool could not be started", error);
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
      try {
        const file = await backend.readProjectFile(project.id, node.path);
        store().updateTab(node.path, { file, error: null });
      } catch (error) {
        store().updateTab(node.path, { error: errorMessage(error) });
      }
    };

    return { openApk, openRecent, removeRecent, decode, cancelDecode, openFile, available: backend.available };
  }, [backend]);
}
