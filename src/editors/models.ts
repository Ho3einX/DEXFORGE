import type { OnMount } from "@monaco-editor/react";

type Monaco = Parameters<OnMount>[1];

let monacoInstance: Monaco | null = null;

export function registerMonaco(monaco: Monaco) {
  monacoInstance = monaco;
}

export function modelUri(path: string): string {
  return `dexforge:///${path.split("/").map(encodeURIComponent).join("/")}`;
}

export function disposeModel(path: string) {
  monacoInstance?.editor.getModel(monacoInstance.Uri.parse(modelUri(path)))?.dispose();
}
