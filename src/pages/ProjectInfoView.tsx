import type { ReactNode } from "react";
import { AlertTriangle, FileCode2, Loader2, Play, Square, Wrench } from "lucide-react";

import { useProjectActions } from "../hooks/useProjectActions";
import { formatBytes } from "../panels/explorerTree";
import { isJobActive, useAppStore } from "../stores/appStore";
import type { JobSnapshot, Project } from "../types/backend";

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mt-5">
      <h2 className="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-fg-secondary">{title}</h2>
      {children}
    </section>
  );
}

function Field({ label, value }: { label: string; value: string | null | undefined }) {
  return (
    <div className="flex gap-3 py-0.5 text-[12px]">
      <dt className="w-28 shrink-0 text-fg-secondary">{label}</dt>
      <dd className="min-w-0 break-all font-mono text-fg-primary">{value ?? "—"}</dd>
    </div>
  );
}

function DecodeStatus({ project, job }: { project: Project; job: JobSnapshot | null }) {
  const { decode, cancelDecode } = useProjectActions();
  const openScreen = useAppStore((state) => state.openScreen);

  if (job && isJobActive(job)) {
    const percent = job.progress === null ? null : Math.round(job.progress * 100);
    return (
      <div className="flex items-center gap-3 rounded border border-line bg-bg-secondary px-3 py-2 text-[12px]" role="status">
        <Loader2 size={14} className="animate-spin text-brand-bright" />
        <span className="min-w-0 flex-1 truncate">
          Decoding with Apktool{percent !== null && ` ${percent}%`}
          {job.message && <span className="text-fg-secondary"> · {job.message}</span>}
        </span>
        <button type="button" className="btn py-0.5" onClick={() => void cancelDecode()}>
          <Square size={11} /> Cancel
        </button>
      </div>
    );
  }

  if (job?.state === "failed" && job.error) {
    return (
      <div className="rounded border border-danger/40 bg-danger/10 px-3 py-2 text-[12px]" role="alert">
        <div className="flex items-start gap-2 text-danger">
          <AlertTriangle size={14} className="mt-0.5 shrink-0" />
          <span className="min-w-0 flex-1 whitespace-pre-wrap break-words">
            Decoding failed ({job.error.code}): {job.error.message}
          </span>
        </div>
        <div className="mt-2 flex gap-2">
          {job.error.code === "tool_not_found" && (
            <button type="button" className="btn py-0.5" onClick={() => openScreen("toolchain")}>
              <Wrench size={11} /> Open Toolchain Manager
            </button>
          )}
          <button type="button" className="btn py-0.5" onClick={() => void decode()}>
            <Play size={11} /> Retry
          </button>
        </div>
      </div>
    );
  }

  const label = job?.state === "cancelled"
    ? "Decoding was cancelled."
    : project.decodedAt
      ? `Decoded with Apktool on ${new Date(project.decodedAt).toLocaleString()}.`
      : "Not decoded yet. Decoding runs apktool d to extract the manifest, resources and Smali.";
  return (
    <div className="flex items-center gap-3 rounded border border-line bg-bg-secondary px-3 py-2 text-[12px]">
      <span className="flex-1 text-fg-secondary">{label}</span>
      <button type="button" className="btn py-0.5" onClick={() => void decode()}>
        <Play size={11} /> {project.decodedAt ? "Decode again" : "Decode"}
      </button>
    </div>
  );
}

interface ToolJobRowProps {
  job: JobSnapshot | null;
  runningLabel: string;
  failedLabel: string;
  idle: ReactNode;
  onCancel(): void;
  onRetry(): void;
}

function ToolJobRow({ job, runningLabel, failedLabel, idle, onCancel, onRetry }: ToolJobRowProps) {
  const openScreen = useAppStore((state) => state.openScreen);
  if (job && isJobActive(job)) {
    const percent = job.progress === null ? null : Math.round(job.progress * 100);
    return (
      <div className="flex items-center gap-3 rounded border border-line bg-bg-secondary px-3 py-2 text-[12px]" role="status">
        <Loader2 size={14} className="animate-spin text-brand-bright" />
        <span className="min-w-0 flex-1 truncate">
          {runningLabel}
          {percent !== null && ` ${percent}%`}
          {job.message && <span className="text-fg-secondary"> · {job.message}</span>}
        </span>
        <button type="button" className="btn py-0.5" onClick={onCancel}>
          <Square size={11} /> Cancel
        </button>
      </div>
    );
  }
  if (job?.state === "failed" && job.error) {
    return (
      <div className="rounded border border-danger/40 bg-danger/10 px-3 py-2 text-[12px]" role="alert">
        <div className="flex items-start gap-2 text-danger">
          <AlertTriangle size={14} className="mt-0.5 shrink-0" />
          <span className="min-w-0 flex-1 whitespace-pre-wrap break-words">
            {failedLabel} ({job.error.code}): {job.error.message}
          </span>
        </div>
        <div className="mt-2 flex gap-2">
          {job.error.code === "tool_not_found" && (
            <button type="button" className="btn py-0.5" onClick={() => openScreen("toolchain")}>
              <Wrench size={11} /> Open Toolchain Manager
            </button>
          )}
          <button type="button" className="btn py-0.5" onClick={onRetry}>
            <Play size={11} /> Retry
          </button>
        </div>
      </div>
    );
  }
  return <>{idle}</>;
}

function SmaliStatus({ project }: { project: Project }) {
  const job = useAppStore((state) => (state.disassembleJobId ? state.jobs[state.disassembleJobId] ?? null : null));
  const { disassemble, cancelJob } = useProjectActions();
  const edits = project.modifiedFiles.length;
  const decoded = project.decodedAt !== null;
  return (
    <ToolJobRow
      job={job}
      runningLabel="Disassembling with baksmali"
      failedLabel="Disassembly failed"
      onCancel={() => void cancelJob(job?.id ?? null)}
      onRetry={() => void disassemble()}
      idle={
        <div className="flex items-center gap-3 rounded border border-line bg-bg-secondary px-3 py-2 text-[12px]">
          <span className="flex-1 text-fg-secondary">
            {decoded
              ? `Smali is edited in Apktool's smali folders, which the rebuild assembles. ${edits === 0 ? "No saved edits." : `${edits} saved ${edits === 1 ? "edit" : "edits"}.`}${job?.state === "cancelled" ? " The last disassembly was cancelled." : ""}`
              : "Decode the APK first; Smali lives in the decoded project."}
          </span>
          <button
            type="button"
            className="btn py-0.5"
            disabled={!decoded}
            title="Regenerate every smali folder from the original DEX files with baksmali, keeping resource and manifest edits"
            onClick={() => void disassemble()}
          >
            <Play size={11} /> Disassemble again
          </button>
        </div>
      }
    />
  );
}

function JavaStatus({ project }: { project: Project }) {
  const job = useAppStore((state) => (state.javaJobId ? state.jobs[state.javaJobId] ?? null : null));
  const { decompileJava, cancelJob } = useProjectActions();
  const java = project.java;
  return (
    <ToolJobRow
      job={job}
      runningLabel="Decompiling with JADX"
      failedLabel="Decompilation failed"
      onCancel={() => void cancelJob(job?.id ?? null)}
      onRetry={() => void decompileJava(true)}
      idle={
        <div className="flex items-center gap-3 rounded border border-line bg-bg-secondary px-3 py-2 text-[12px]">
          <FileCode2 size={14} className="shrink-0 text-brand-bright" />
          <span className="flex-1 text-fg-secondary">
            {java
              ? `Java sources from JADX, ${new Date(java.decompiledAt).toLocaleString()}${java.errors > 0 ? `, ${java.errors} parts JADX could not decompile` : ""}. Read-only; Java recompilation is not part of the MVP.`
              : "Java view not generated yet. JADX output is read-only; Java recompilation is not part of the MVP."}
          </span>
          <button type="button" className="btn py-0.5" onClick={() => void decompileJava(Boolean(java))}>
            <Play size={11} /> {java ? "Decompile again" : "Decompile to Java"}
          </button>
        </div>
      }
    />
  );
}

export function ProjectInfoView({ project }: { project: Project }) {
  const job = useAppStore((state) => (state.decodeJobId ? state.jobs[state.decodeJobId] ?? null : null));
  const { disassemble } = useProjectActions();
  const manifest = project.manifest;
  const apk = project.apk;
  const libraryCount = apk.nativeAbis.reduce((total, abi) => total + abi.libraries.length, 0);

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-4xl px-6 py-5">
        <h1 className="text-[16px] font-semibold">{project.name}</h1>
        <p className="mt-0.5 truncate font-mono text-[11px] text-fg-secondary" title={project.sourcePath}>
          {project.sourcePath}
        </p>
        <div className="mt-3 space-y-2">
          <DecodeStatus project={project} job={job} />
          <SmaliStatus project={project} />
          <JavaStatus project={project} />
        </div>

        <div className="grid grid-cols-1 gap-x-8 md:grid-cols-2">
          <Section title="Manifest">
            {project.manifestError && (
              <p role="alert" className="mb-1 text-[12px] text-danger">
                The decoded manifest could not be read: {project.manifestError}
              </p>
            )}
            <dl>
              <Field label="Package" value={manifest?.packageName} />
              <Field label="Version name" value={manifest?.versionName} />
              <Field label="Version code" value={manifest?.versionCode} />
              <Field label="Min SDK" value={manifest?.minSdk} />
              <Field label="Target SDK" value={manifest?.targetSdk} />
            </dl>
            {!manifest && !project.manifestError && (
              <p className="mt-1 text-[11px] text-fg-secondary">Available after Apktool decodes the manifest.</p>
            )}
          </Section>

          <Section title="Contents">
            <dl>
              <Field label="APK size" value={formatBytes(apk.fileSize)} />
              <Field label="Zip entries" value={String(apk.entryCount)} />
              <Field label="Resources" value={`${apk.resources.count} files, ${formatBytes(apk.resources.totalSize)}${apk.hasResourceTable ? " + resources.arsc" : ""}`} />
              <Field label="Assets" value={`${apk.assets.count} files, ${formatBytes(apk.assets.totalSize)}`} />
              <Field label="Native libraries" value={`${libraryCount} in ${apk.nativeAbis.length} ABIs`} />
              <Field label="Other entries" value={String(apk.other.count)} />
            </dl>
          </Section>
        </div>

        <Section title={`DEX files (${apk.dexFiles.length})`}>
          {apk.dexFiles.length === 0 ? (
            <p className="text-[12px] text-fg-secondary">This APK contains no classes.dex files.</p>
          ) : (
            <table className="w-full text-left text-[12px]">
              <thead className="text-[11px] text-fg-secondary">
                <tr className="border-b border-line">
                  <th className="py-1 font-normal">File</th>
                  <th className="py-1 font-normal">Size</th>
                  <th className="py-1 font-normal">DEX version</th>
                  <th className="py-1 font-normal">Classes</th>
                  <th className="py-1 font-normal" />
                </tr>
              </thead>
              <tbody>
                {apk.dexFiles.map((dex) => (
                  <tr key={dex.name} className="border-b border-line/60">
                    <td className="py-1 font-mono">{dex.name}</td>
                    <td className="py-1">{formatBytes(dex.size)}</td>
                    {dex.header ? (
                      <>
                        <td className="py-1 font-mono">{dex.header.version}</td>
                        <td className="py-1">{dex.header.classDefs}</td>
                      </>
                    ) : (
                      <td colSpan={2} className="py-1 text-danger">
                        Invalid header: {dex.error}
                      </td>
                    )}
                    <td className="py-1 text-right">
                      <button
                        type="button"
                        disabled={project.decodedAt === null}
                        aria-label={`Disassemble ${dex.name}`}
                        onClick={() => void disassemble(dex.name)}
                        className="text-[11px] text-brand-bright enabled:hover:underline disabled:text-fg-secondary/60"
                      >
                        Disassemble
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Section>

        <div className="grid grid-cols-1 gap-x-8 md:grid-cols-2">
          <Section title={`Permissions (${manifest?.permissions.length ?? 0})`}>
            {manifest && manifest.permissions.length > 0 ? (
              <ul className="space-y-0.5 font-mono text-[12px]">
                {manifest.permissions.map((permission) => (
                  <li key={permission} className="break-all">{permission}</li>
                ))}
              </ul>
            ) : (
              <p className="text-[12px] text-fg-secondary">{manifest ? "No permissions requested." : "Available after decoding."}</p>
            )}
          </Section>

          <Section title="Native libraries">
            {apk.nativeAbis.length === 0 ? (
              <p className="text-[12px] text-fg-secondary">No native libraries.</p>
            ) : (
              <ul className="space-y-1 text-[12px]">
                {apk.nativeAbis.map((abi) => (
                  <li key={abi.abi}>
                    <span className="font-mono text-brand-bright">{abi.abi}</span>
                    <span className="text-fg-secondary"> · {abi.libraries.map((lib) => lib.name).join(", ")}</span>
                  </li>
                ))}
              </ul>
            )}
          </Section>
        </div>
      </div>
    </div>
  );
}
