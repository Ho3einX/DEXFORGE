import { useEffect, useState, type ReactNode } from "react";
import { FolderOpen } from "lucide-react";

import { CodeEditor } from "../editors/CodeEditor";
import { errorMessage } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { useAppStore } from "../stores/appStore";
import type { AppSettings, LogLevel } from "../types/backend";

type Tab = "form" | "json";

function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="grid grid-cols-[180px_minmax(0,1fr)] items-start gap-4 py-2">
      <span className="pt-1 text-[12px]">
        {label}
        {hint && <span className="mt-0.5 block text-[11px] leading-4 text-fg-secondary">{hint}</span>}
      </span>
      <span>{children}</span>
    </label>
  );
}

function PathField({ value, placeholder, onChange, label }: { value: string | null; placeholder?: string; onChange: (value: string | null) => void; label: string }) {
  const backend = useBackend();
  return (
    <span className="flex gap-1">
      <input
        className="field font-mono"
        aria-label={label}
        value={value ?? ""}
        placeholder={placeholder}
        onChange={(event) => onChange(event.target.value.trim() === "" ? null : event.target.value)}
      />
      <button
        type="button"
        className="btn"
        disabled={!backend.available}
        onClick={async () => {
          const picked = await backend.pickPath({ directory: true, title: label }).catch(() => null);
          if (picked) onChange(picked);
        }}
      >
        <FolderOpen size={12} /> Browse
      </button>
    </span>
  );
}

function SettingsForm({ settings }: { settings: AppSettings }) {
  const backend = useBackend();
  const info = useAppStore((state) => state.info);
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [status, setStatus] = useState<{ kind: "ok" | "error"; text: string } | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);

  useEffect(() => setDraft(settings), [settings]);

  const dirty = JSON.stringify(draft) !== JSON.stringify(settings);
  const editor = (patch: Partial<AppSettings["editor"]>) => setDraft({ ...draft, editor: { ...draft.editor, ...patch } });
  const toolchain = (patch: Partial<AppSettings["toolchain"]>) => setDraft({ ...draft, toolchain: { ...draft.toolchain, ...patch } });

  const save = async () => {
    try {
      await backend.updateSettings({
        editor: draft.editor,
        toolchain: { ...draft.toolchain, toolPaths: undefined },
        logging: draft.logging,
      });
      setStatus({ kind: "ok", text: "Settings saved." });
    } catch (failure) {
      setStatus({ kind: "error", text: errorMessage(failure) });
    }
  };

  const reset = async () => {
    try {
      await backend.resetSettings();
      setConfirmReset(false);
      setStatus({ kind: "ok", text: "Settings restored to defaults." });
    } catch (failure) {
      setStatus({ kind: "error", text: errorMessage(failure) });
    }
  };

  return (
    <div className="max-w-3xl px-6 py-4">
      <h2 className="border-b border-line pb-1 text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">Toolchain</h2>
      <Field label="Java home" hint="JDK folder. Empty uses JAVA_HOME, then PATH.">
        <PathField label="Java home" value={draft.toolchain.javaHome} onChange={(javaHome) => toolchain({ javaHome })} placeholder="Use JAVA_HOME" />
      </Field>
      <Field label="Android SDK root" hint="Empty uses ANDROID_HOME or ANDROID_SDK_ROOT.">
        <PathField label="Android SDK root" value={draft.toolchain.androidSdkRoot} onChange={(androidSdkRoot) => toolchain({ androidSdkRoot })} placeholder="Use ANDROID_HOME" />
      </Field>
      <Field label="Managed tools folder" hint="Where npm run tools:fetch installs JADX, Apktool and Smali.">
        <PathField
          label="Managed tools folder"
          value={draft.toolchain.managedToolsDir}
          onChange={(managedToolsDir) => toolchain({ managedToolsDir })}
          placeholder={info?.defaultManagedToolsDir ?? "Default application tools folder"}
        />
      </Field>
      <Field label="Process timeout" hint="Seconds before a tool invocation is stopped (5 to 3600).">
        <input
          type="number"
          className="field w-28"
          aria-label="Process timeout"
          min={5}
          max={3600}
          value={draft.toolchain.processTimeoutSecs}
          onChange={(event) => toolchain({ processTimeoutSecs: Number(event.target.value) })}
        />
      </Field>
      <Field label="Detect on startup">
        <input type="checkbox" aria-label="Detect on startup" checked={draft.toolchain.detectOnStartup} onChange={(event) => toolchain({ detectOnStartup: event.target.checked })} />
      </Field>

      <h2 className="mt-4 border-b border-line pb-1 text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">Editor</h2>
      <Field label="Font family">
        <input className="field font-mono" aria-label="Font family" value={draft.editor.fontFamily} onChange={(event) => editor({ fontFamily: event.target.value })} />
      </Field>
      <Field label="Font size" hint="8 to 40.">
        <input type="number" className="field w-28" aria-label="Font size" min={8} max={40} value={draft.editor.fontSize} onChange={(event) => editor({ fontSize: Number(event.target.value) })} />
      </Field>
      <Field label="Tab size" hint="1 to 16.">
        <input type="number" className="field w-28" aria-label="Tab size" min={1} max={16} value={draft.editor.tabSize} onChange={(event) => editor({ tabSize: Number(event.target.value) })} />
      </Field>
      <Field label="Word wrap">
        <input type="checkbox" aria-label="Word wrap" checked={draft.editor.wordWrap} onChange={(event) => editor({ wordWrap: event.target.checked })} />
      </Field>
      <Field label="Minimap">
        <input type="checkbox" aria-label="Minimap" checked={draft.editor.minimap} onChange={(event) => editor({ minimap: event.target.checked })} />
      </Field>

      <h2 className="mt-4 border-b border-line pb-1 text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">Logging</h2>
      <Field label="Log level" hint="Secrets are redacted at every level.">
        <select className="field w-32" aria-label="Log level" value={draft.logging.level} onChange={(event) => setDraft({ ...draft, logging: { level: event.target.value as LogLevel } })}>
          {(["error", "warn", "info", "debug", "trace"] as LogLevel[]).map((level) => (
            <option key={level} value={level}>
              {level}
            </option>
          ))}
        </select>
      </Field>

      <div className="mt-4 flex items-center gap-2 border-t border-line pt-3">
        <button type="button" className="btn btn-primary" disabled={!dirty || !backend.available} onClick={save}>
          Save changes
        </button>
        <button type="button" className="btn" disabled={!dirty} onClick={() => setDraft(settings)}>
          Discard
        </button>
        {confirmReset ? (
          <>
            <span className="ml-4 text-[12px] text-warning">Reset every setting, including tool paths?</span>
            <button type="button" className="btn" onClick={reset}>
              Confirm reset
            </button>
            <button type="button" className="btn" onClick={() => setConfirmReset(false)}>
              Keep settings
            </button>
          </>
        ) : (
          <button type="button" className="btn ml-auto" disabled={!backend.available} onClick={() => setConfirmReset(true)}>
            Reset to defaults
          </button>
        )}
      </div>
      {status && <p role="status" className={`mt-2 text-[12px] ${status.kind === "ok" ? "text-success" : "text-danger"}`}>{status.text}</p>}

      {info && (
        <>
          <h2 className="mt-6 border-b border-line pb-1 text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">About</h2>
          <dl className="mt-2 grid grid-cols-[110px_1fr] gap-x-3 gap-y-0.5 text-[11px]">
            {([
              ["Version", `${info.name} ${info.version}`],
              ["Platform", `${info.os} ${info.arch}`],
              ["Data folder", info.dataDir],
              ["Database", info.databasePath],
              ["Log file", info.logFile ?? "—"],
            ] as [string, string][]).map(([label, value]) => (
              <div key={label} className="contents">
                <dt className="text-fg-secondary">{label}</dt>
                <dd className="selectable break-all font-mono">{value}</dd>
              </div>
            ))}
          </dl>
        </>
      )}
    </div>
  );
}

function SettingsJson({ settings }: { settings: AppSettings }) {
  const backend = useBackend();
  const original = JSON.stringify(settings, null, 2);
  const [text, setText] = useState(original);
  const [status, setStatus] = useState<{ kind: "ok" | "error"; text: string } | null>(null);

  useEffect(() => setText(original), [original]);

  const apply = async () => {
    let parsed: unknown;
    try {
      parsed = JSON.parse(text);
    } catch (failure) {
      setStatus({ kind: "error", text: `Invalid JSON: ${errorMessage(failure)}` });
      return;
    }
    try {
      await backend.updateSettings(parsed as Record<string, unknown>);
      setStatus({ kind: "ok", text: "Settings applied." });
    } catch (failure) {
      setStatus({ kind: "error", text: errorMessage(failure) });
    }
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center gap-2 border-b border-line px-4 py-1.5">
        <span className="text-[11px] text-fg-secondary">Edits are validated by the Rust settings manager before they are stored.</span>
        {status && <span className={`text-[12px] ${status.kind === "ok" ? "text-success" : "text-danger"}`}>{status.text}</span>}
        <button type="button" className="btn ml-auto" disabled={text === original} onClick={() => setText(original)}>
          Revert
        </button>
        <button type="button" className="btn btn-primary" disabled={text === original || !backend.available} onClick={apply}>
          Apply
        </button>
      </div>
      <div className="min-h-0 flex-1">
        <CodeEditor value={text} language="json" onChange={setText} ariaLabel="Settings JSON" />
      </div>
    </div>
  );
}

export function SettingsPage() {
  const settings = useAppStore((state) => state.settings);
  const [tab, setTab] = useState<Tab>("form");
  return (
    <div className="flex h-full flex-col">
      <div className="flex shrink-0 items-center gap-3 border-b border-line px-4 py-2">
        <h1 className="text-[14px] font-semibold">Application Settings</h1>
        <div role="tablist" className="ml-4 flex gap-0.5">
          {(["form", "json"] as Tab[]).map((id) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={tab === id}
              onClick={() => setTab(id)}
              className={`rounded px-2 py-0.5 text-[12px] ${tab === id ? "bg-bg-panel text-fg-primary" : "text-fg-secondary hover:text-fg-primary"}`}
            >
              {id === "form" ? "Settings" : "settings.json"}
            </button>
          ))}
        </div>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {!settings ? (
          <p className="px-6 py-4 text-[12px] text-fg-secondary">Settings load from the Rust core, which is not connected.</p>
        ) : tab === "form" ? (
          <SettingsForm settings={settings} />
        ) : (
          <SettingsJson settings={settings} />
        )}
      </div>
    </div>
  );
}
