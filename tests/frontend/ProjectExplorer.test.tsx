import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import { ProjectExplorer } from "../../src/panels/ProjectExplorer";
import { countFiles, filterTree, formatBytes } from "../../src/panels/explorerTree";
import { useAppStore } from "../../src/stores/appStore";
import { fakeBackend, project, projectTree, renderWithBackend, resetStore } from "./fixtures";

describe("explorer tree helpers", () => {
  it("filters by name and keeps the folders that lead to matches", () => {
    const result = filterTree(projectTree(), "main");
    expect(result.matches).toBe(1);
    expect(result.truncated).toBe(false);
    expect(result.groups.map((group) => group.id)).toEqual(["smali"]);
    const smali = result.groups[0].nodes[0];
    expect(smali.children[0].children.map((node) => node.name)).toEqual(["Main.smali"]);
  });

  it("caps the number of matches", () => {
    const result = filterTree(projectTree(), ".", 2);
    expect(result.matches).toBe(2);
    expect(result.truncated).toBe(true);
  });

  it("returns the tree unchanged for an empty query and counts files", () => {
    const tree = projectTree();
    expect(filterTree(tree, "  ").groups).toBe(tree);
    expect(countFiles(tree[2].nodes)).toBe(2);
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5.0 MB");
  });
});

describe("ProjectExplorer", () => {
  beforeEach(resetStore);

  it("offers to open an APK when no project is open", async () => {
    const backend = fakeBackend({ pickPath: async () => "/home/user/tiny.apk" });
    renderWithBackend(<ProjectExplorer />, backend);
    await userEvent.click(screen.getByRole("button", { name: /open apk/i }));
    expect(backend.importApk).toHaveBeenCalledWith("/home/user/tiny.apk");
    expect(useAppStore.getState().project?.id).toBe("tiny-1a2b3c4d");
    expect(useAppStore.getState().decodeJobId).toBe("decode-job");
  });

  it("shows the grouped tree and opens files in tabs", async () => {
    useAppStore.setState({ project: project(), tree: projectTree() });
    const backend = fakeBackend();
    renderWithBackend(<ProjectExplorer />, backend);
    const tree = screen.getByRole("tree", { name: "Project tree" });
    for (const label of ["Manifest", "Resources", "Smali", "Assets", "Native Libraries", "Original"]) {
      expect(within(tree).getByRole("button", { name: new RegExp(`^${label}`) })).toBeInTheDocument();
    }
    await userEvent.click(within(tree).getByRole("button", { name: "AndroidManifest.xml" }));
    expect(backend.readProjectFile).toHaveBeenCalledWith("tiny-1a2b3c4d", "decoded/AndroidManifest.xml");
    const state = useAppStore.getState();
    expect(state.activeTab).toBe("decoded/AndroidManifest.xml");
    expect(state.tabs[0].file?.content).toBe("<manifest/>");

    await userEvent.click(within(tree).getByRole("button", { name: /^Smali/ }));
    await userEvent.click(within(tree).getByRole("button", { name: "smali" }));
    await userEvent.click(within(tree).getByRole("button", { name: "com" }));
    expect(within(tree).getByRole("button", { name: "Helper.smali" })).toBeInTheDocument();
  });

  it("filters files by name", async () => {
    useAppStore.setState({ project: project(), tree: projectTree() });
    renderWithBackend(<ProjectExplorer />);
    await userEvent.type(screen.getByLabelText("Filter files"), "helper");
    const tree = screen.getByRole("tree", { name: "Project tree" });
    expect(within(tree).getByRole("button", { name: "Helper.smali" })).toBeInTheDocument();
    expect(within(tree).queryByRole("button", { name: "Main.smali" })).not.toBeInTheDocument();
    expect(within(tree).queryByRole("button", { name: /^Manifest/ })).not.toBeInTheDocument();
    expect(screen.getByText("1 matching files")).toBeInTheDocument();
  });

  it("marks groups that need decoding and shows tree errors", async () => {
    const empty = projectTree().map((group) => (group.id === "original" ? group : { ...group, nodes: [] }));
    useAppStore.setState({ project: project({ decodedAt: null, manifest: null }), tree: empty, treeError: "reading tree failed" });
    renderWithBackend(<ProjectExplorer />);
    expect(screen.getByText("Not decoded yet")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("reading tree failed");
  });
});
