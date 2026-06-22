import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { DroppedPath, TreeNode, Workspace, WorkspaceUiState } from "$lib/types/workspace";
import { isDesktopRuntime } from "./runtime";

export interface WorkspaceService {
  chooseFolder(): Promise<string | null>;
  registerRoot(path: string): Promise<Workspace>;
  close(rootId: string): Promise<void>;
  forgetRecent(path: string): Promise<void>;
  listDirectory(
    rootId: string,
    relativePath: string,
    fullFileMode: boolean,
    showHiddenFiles: boolean,
    respectIgnoredFiles: boolean,
  ): Promise<TreeNode[]>;
  getUiState(rootId: string): Promise<WorkspaceUiState>;
  saveUiState(rootId: string, state: WorkspaceUiState): Promise<void>;
  create(rootId: string, parentRelativePath: string, name: string, folder: boolean): Promise<void>;
  rename(rootId: string, relativePath: string, newName: string): Promise<void>;
  move(rootId: string, relativePath: string, destinationFolder: string): Promise<void>;
  delete(rootId: string, relativePath: string): Promise<void>;
  duplicate(rootId: string, relativePath: string): Promise<void>;
  reveal(rootId: string, relativePath: string): Promise<void>;
  inspectDroppedPath(path: string, rootId?: string): Promise<DroppedPath>;
}

export const workspaceService: WorkspaceService = {
  async chooseFolder() {
    if (!isDesktopRuntime()) return null;
    const selected = await open({ directory: true, multiple: false });
    return typeof selected === "string" ? selected : null;
  },
  registerRoot(path) {
    return invoke("register_workspace_root", { path });
  },
  close(rootId) {
    return invoke("close_workspace", { rootId });
  },
  forgetRecent(path) {
    return invoke("forget_recent_workspace", { path });
  },
  listDirectory(rootId, relativePath, fullFileMode, showHiddenFiles, respectIgnoredFiles) {
    return invoke("list_directory", {
      rootId,
      relativePath,
      fullFileMode,
      showHiddenFiles,
      respectIgnoredFiles,
    });
  },
  getUiState(rootId) {
    return invoke("get_workspace_ui_state", { rootId });
  },
  saveUiState(rootId, workspaceState) {
    return invoke("save_workspace_ui_state", { rootId, workspaceState });
  },
  create(rootId, parentRelativePath, name, folder) {
    return invoke("create_workspace_entry", { rootId, parentRelativePath, name, folder });
  },
  rename(rootId, relativePath, newName) {
    return invoke("rename_workspace_entry", { rootId, relativePath, newName });
  },
  move(rootId, relativePath, destinationFolder) {
    return invoke("move_workspace_entry", { rootId, relativePath, destinationFolder });
  },
  delete(rootId, relativePath) {
    return invoke("delete_workspace_entry", { rootId, relativePath });
  },
  duplicate(rootId, relativePath) {
    return invoke("duplicate_workspace_entry", { rootId, relativePath });
  },
  reveal(rootId, relativePath) {
    return invoke("reveal_workspace_entry", { rootId, relativePath });
  },
  inspectDroppedPath(path, rootId) {
    return invoke("inspect_dropped_path", { path, rootId });
  },
};
