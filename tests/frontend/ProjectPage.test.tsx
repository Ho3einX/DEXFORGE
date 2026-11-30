import { act, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { ProjectPage } from "../../src/pages/ProjectPage";
import { BackendError } from "../../src/services/backend";
import { newTab, useAppStore } from "../../src/stores/appStore";
import { fakeBackend, job, project, projectTree, renderWithBackend, resetStore } from "./fixtures";

describe("Project info view", () => {
  beforeEach(resetStore);

  it("shows manifest details, permissions, DEX files and native libraries", () => {
    useAppStore.setState({ project: project(), screen: "project" });
    renderWithBackend(<ProjectPage />);
    expect(screen.getByText("com.example.tiny")).toBeInTheDocument();
    expect(screen.getByText("1.2.3")).toBeInTheDocument();
    expect(screen.getByText("21")).toBeInTheDocument();
    expect(screen.getByText("34")).toBeInTheDocument();
    expect(screen.getByText("android.permission.CAMERA")).toBeInTheDocument();
    const dexRow = screen.getByText("classes.dex").closest("tr") as HTMLElement;
    expect(within(dexRow).getByText("035")).toBeInTheDocument();
    expect(within(dexRow).getByText("12")).toBeInTheDocument();
    expect(screen.getByText(/Invalid header: missing the DEX magic/)).toBeInTheDocument();
    expect(screen.getByText("arm64-v8a")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /decode again/i })).toBeInTheDocument();
  });

  it("reports a missing Apktool and links to the Toolchain Manager", async () => {
    const failed = job({
      id: "decode-job",
      kind: "project.decode",
      state: "failed",
      cancellable: false,
      error: { code: "tool_not_found", message: "tool `apktool` is not available" },
    });
    useAppStore.setState({
      project: project({ decodedAt: null, manifest: null }),
      decodeJobId: failed.id,
      jobs: { [failed.id]: failed },
      screen: "project",
    });
    const backend = fakeBackend();
    renderWithBackend(<ProjectPage />, backend);
    expect(screen.getByRole("alert")).toHaveTextContent("Decoding failed (tool_not_found): tool `apktool` is not available");
    expect(screen.getByText("Available after Apktool decodes the manifest.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /retry/i }));
    expect(backend.decodeProject).toHaveBeenCalledWith("tiny-1a2b3c4d", false);
    await userEvent.click(screen.getByRole("button", { name: /open toolchain manager/i }));
    expect(useAppStore.getState().screen).toBe("toolchain");
  });

  it("shows decode progress and cancels the job", async () => {
    const running = job({ id: "decode-job", kind: "project.decode", progress: 0.4, message: "Baksmaling classes.dex..." });
    useAppStore.setState({ project: project({ decodedAt: null }), decodeJobId: running.id, jobs: { [running.id]: running }, screen: "project" });
    const backend = fakeBackend();
    renderWithBackend(<ProjectPage />, backend);
    expect(screen.getByRole("status")).toHaveTextContent("Decoding with Apktool 40%");
    await userEvent.click(screen.getByRole("button", { name: /cancel/i }));
    expect(backend.cancelJob).toHaveBeenCalledWith("decode-job");
  });

  it("shows the manifest parse error", () => {
    useAppStore.setState({ project: project({ manifest: null, manifestError: "no <manifest> element" }), screen: "project" });
    renderWithBackend(<ProjectPage />);
    expect(screen.getByRole("alert")).toHaveTextContent("no <manifest> element");
  });
});

describe("File tabs", () => {
  beforeEach(resetStore);

  const tab = (path: string, file: Partial<NonNullable<ReturnType<typeof useAppStore.getState>["tabs"][number]["file"]>>) => {
    const loaded = { path, name: path, size: 10, kind: "text" as const, language: "smali", content: "", limit: 2097152, editable: false, ...file };
    return { ...newTab(path, path.split("/").pop() ?? path), file: loaded, content: loaded.content };
  };

  it("renders text read-only, binary and oversized files as info, and closes tabs", async () => {
    useAppStore.setState({
      project: project(),
      screen: "project",
      tabs: [
        tab("decoded/smali/com/Main.smali", { content: ".class public LMain;" }),
        tab("tiny.apk", { kind: "binary", size: 4096 }),
        tab("decoded/assets/big.json", { kind: "tooLarge", size: 5 * 1024 * 1024 }),
      ],
      activeTab: "decoded/smali/com/Main.smali",
    });
    renderWithBackend(<ProjectPage />);
    expect(screen.getByLabelText("decoded/smali/com/Main.smali")).toHaveValue(".class public LMain;");

    await userEvent.click(screen.getByRole("tab", { name: "tiny.apk" }));
    expect(screen.getByText("Binary file")).toBeInTheDocument();
    expect(screen.getByText(/4.0 KB of binary data/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("tab", { name: "big.json" }));
    expect(screen.getByText("File too large to view")).toBeInTheDocument();
    expect(screen.getByText(/5.0 MB, above the 2.0 MB viewer limit/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Close big.json" }));
    expect(useAppStore.getState().activeTab).toBe("tiny.apk");
    await userEvent.click(screen.getByRole("tab", { name: /project info/i }));
    expect(screen.getByText("com.example.tiny")).toBeInTheDocument();
  });

  it("shows read errors in the tab", () => {
    useAppStore.setState({
      project: project(),
      screen: "project",
      tabs: [{ ...newTab("decoded/x.xml", "x.xml"), error: "invalid input: outside the project" }],
      activeTab: "decoded/x.xml",
    });
    renderWithBackend(<ProjectPage />);
    expect(screen.getByText("The file could not be opened")).toBeInTheDocument();
    expect(screen.getByText("invalid input: outside the project")).toBeInTheDocument();
  });
});

describe("Projects in the app shell", () => {
  beforeEach(resetStore);

  const recent = [
    { id: "tiny-1a2b3c4d", name: "tiny", packageName: "com.example.tiny", projectDir: "/p/tiny", openedAt: 2, available: true },
    { id: "gone-00000000", name: "gone", packageName: null, projectDir: "/p/gone", openedAt: 1, available: false },
  ];

  it("lists recent projects on Welcome and reopens them", async () => {
    const backend = fakeBackend({ recentProjects: async () => recent });
    renderWithBackend(<App />, backend);
    const list = await screen.findByRole("list", { name: "Recent projects" });
    expect(within(list).getByRole("button", { name: /^gone/ })).toBeDisabled();
    await userEvent.click(within(list).getByRole("button", { name: /^tiny/ }));
    expect(backend.openProject).toHaveBeenCalledWith("tiny-1a2b3c4d");
    expect(backend.projectTree).toHaveBeenCalledWith("tiny-1a2b3c4d");
    expect(useAppStore.getState().screen).toBe("project");
    expect(await screen.findByText("com.example.tiny", { selector: "dd" })).toBeInTheDocument();
  });

  it("opens APKs and recent projects from the File menu", async () => {
    const backend = fakeBackend({ recentProjects: async () => recent, pickPath: async () => "/home/user/tiny.apk" });
    renderWithBackend(<App />, backend);
    await screen.findByRole("list", { name: "Recent projects" });

    await userEvent.click(screen.getByRole("menuitem", { name: "File" }));
    await userEvent.click(screen.getByRole("menuitem", { name: /open recent/i }));
    const submenu = screen.getByRole("menu", { name: "Open Recent" });
    expect(within(submenu).getByRole("menuitem", { name: /gone/ })).toBeDisabled();
    await userEvent.click(within(submenu).getByRole("menuitem", { name: /tiny/ }));
    expect(backend.openProject).toHaveBeenCalledWith("tiny-1a2b3c4d");

    await userEvent.click(screen.getByRole("menuitem", { name: "File" }));
    await userEvent.click(screen.getByRole("menuitem", { name: /open apk/i }));
    expect(backend.importApk).toHaveBeenCalledWith("/home/user/tiny.apk");
  });

  it("surfaces import errors and refreshes the project when decoding finishes", async () => {
    const backend = fakeBackend({
      pickPath: async () => "/home/user/notes.apk",
      importApk: async () => Promise.reject(new BackendError({ code: "invalid_apk", message: "invalid APK: not a readable zip archive" })),
    });
    renderWithBackend(<App />, backend);
    await userEvent.click(screen.getAllByRole("button", { name: /open apk/i })[0]);
    expect(await screen.findByRole("alert")).toHaveTextContent("The APK could not be imported: invalid APK: not a readable zip archive");

    act(() => useAppStore.setState({ project: project({ decodedAt: null, manifest: null }), tree: projectTree(), screen: "project" }));
    act(() => backend.emit({ type: "projectUpdated", payload: project({ decodedAt: 5 }) }));
    expect(useAppStore.getState().project?.decodedAt).toBe(5);
    expect(backend.projectTree).toHaveBeenCalledWith("tiny-1a2b3c4d");
  });
});
