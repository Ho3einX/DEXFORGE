import Editor, { type OnMount } from "@monaco-editor/react";

import { useAppStore } from "../stores/appStore";
import { DEXFORGE_THEME } from "./theme";

export interface CodeEditorProps {
  value: string;
  language: string;
  readOnly?: boolean;
  onChange?: (value: string) => void;
  onMount?: OnMount;
  ariaLabel?: string;
}

export function CodeEditor({ value, language, readOnly = false, onChange, onMount, ariaLabel }: CodeEditorProps) {
  const editorSettings = useAppStore((state) => state.settings?.editor);
  return (
    <Editor
      value={value}
      language={language}
      theme={DEXFORGE_THEME}
      onChange={(next) => onChange?.(next ?? "")}
      onMount={onMount}
      loading={<div className="p-3 text-xs text-fg-secondary">Loading editor…</div>}
      options={{
        readOnly,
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
