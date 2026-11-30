import Editor, { type OnMount } from "@monaco-editor/react";
import { useEffect, useRef, useState } from "react";

import type { RevealTarget } from "../stores/appStore";
import { useAppStore } from "../stores/appStore";
import type { Diagnostic } from "../types/backend";
import { modelUri, registerMonaco } from "./models";
import { DEXFORGE_THEME } from "./theme";

type MonacoEditor = Parameters<OnMount>[0];
type Monaco = Parameters<OnMount>[1];

const MARKER_OWNER = "dexforge";

export interface CodeEditorProps {
  value: string;
  language: string;
  readOnly?: boolean;
  onChange?: (value: string) => void;
  onMount?: OnMount;
  ariaLabel?: string;
  path?: string;
  markers?: Diagnostic[];
  reveal?: RevealTarget | null;
}

export function CodeEditor({ value, language, readOnly = false, onChange, onMount, ariaLabel, path, markers, reveal }: CodeEditorProps) {
  const editorSettings = useAppStore((state) => state.settings?.editor);
  const editorRef = useRef<MonacoEditor | null>(null);
  const monacoRef = useRef<Monaco | null>(null);
  const [ready, setReady] = useState(false);

  const handleMount: OnMount = (editor, monaco) => {
    editorRef.current = editor;
    monacoRef.current = monaco;
    registerMonaco(monaco);
    const model = editor.getModel();
    if (model && model.getValue() !== value) model.setValue(value);
    setReady(true);
    onMount?.(editor, monaco);
  };

  useEffect(() => {
    const model = editorRef.current?.getModel();
    const monaco = monacoRef.current;
    if (!ready || !model || !monaco) return;
    const lines = model.getLineCount();
    monaco.editor.setModelMarkers(
      model,
      MARKER_OWNER,
      (markers ?? []).map((marker) => {
        const line = Math.min(Math.max(marker.line ?? 1, 1), lines);
        return {
          severity: monaco.MarkerSeverity.Error,
          message: marker.message,
          startLineNumber: line,
          startColumn: marker.column ?? 1,
          endLineNumber: line,
          endColumn: model.getLineMaxColumn(line),
        };
      }),
    );
  }, [markers, ready]);

  useEffect(() => {
    const editor = editorRef.current;
    if (!ready || !editor || !reveal) return;
    editor.revealLineInCenter(reveal.line);
    editor.setPosition({ lineNumber: reveal.line, column: reveal.column });
    editor.focus();
  }, [reveal, ready]);

  return (
    <Editor
      value={value}
      language={language}
      path={path ? modelUri(path) : undefined}
      keepCurrentModel={Boolean(path)}
      theme={DEXFORGE_THEME}
      onChange={(next) => onChange?.(next ?? "")}
      onMount={handleMount}
      loading={<div className="p-3 text-xs text-fg-secondary">Loading editor…</div>}
      options={{
        readOnly,
        readOnlyMessage: { value: "This file is read-only." },
        ariaLabel,
        automaticLayout: true,
        fontFamily: editorSettings?.fontFamily,
        fontSize: editorSettings?.fontSize ?? 13,
        tabSize: editorSettings?.tabSize ?? 4,
        wordWrap: editorSettings?.wordWrap ? "on" : "off",
        minimap: { enabled: editorSettings?.minimap ?? true },
        scrollBeyondLastLine: false,
        renderLineHighlight: "line",
        folding: true,
        lineNumbers: "on",
      }}
    />
  );
}
