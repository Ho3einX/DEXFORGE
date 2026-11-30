import { loader } from "@monaco-editor/react";
import * as monaco from "monaco-editor/editor/editor.api";
import "monaco-editor/languages/features/json/register";
import "monaco-editor/languages/definitions/java/register";
import "monaco-editor/languages/definitions/xml/register";
import EditorWorker from "monaco-editor/editor/editor.worker?worker";
import JsonWorker from "monaco-editor/languages/features/json/json.worker?worker";

import { DEXFORGE_THEME } from "./theme";

let configured = false;


export function configureMonaco() {
  if (configured) return;
  configured = true;

  self.MonacoEnvironment = {
    getWorker(_workerId: string, label: string) {
      if (label === "json") return new JsonWorker();
      return new EditorWorker();
    },
  };

  monaco.editor.defineTheme(DEXFORGE_THEME, {
    base: "vs-dark",
    inherit: true,
    rules: [
      { token: "comment", foreground: "64748B" },
      { token: "keyword", foreground: "3B82F6" },
      { token: "string", foreground: "93C5FD" },
      { token: "number", foreground: "F59E0B" },
      { token: "type", foreground: "60A5FA" },
    ],
    colors: {
      "editor.background": "#0B1120",
      "editor.foreground": "#F8FAFC",
      "editorLineNumber.foreground": "#475569",
      "editorLineNumber.activeForeground": "#94A3B8",
      "editor.selectionBackground": "#2563EB55",
      "editor.lineHighlightBackground": "#111827",
      "editorCursor.foreground": "#3B82F6",
      "editorIndentGuide.background1": "#1E293B",
      "editorWidget.background": "#172033",
      "editorWidget.border": "#263449",
      "scrollbarSlider.background": "#26344980",
    },
  });

  loader.config({ monaco });
}
