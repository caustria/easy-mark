import { get, writable } from "svelte/store";
import { settingsService } from "$lib/services/settings";
import { workspaceService, type WorkspaceService } from "$lib/services/workspace";
import { watcherService } from "$lib/services/watcher";
import type { FilesystemEvent } from "$lib/types/filesystem";
import type { GitFileStatus } from "$lib/types/git";
import type { AppSettings } from "$lib/types/settings";
import type {
  PersistedEditorState,
  TreeNode,
  Workspace,
  WorkspaceUiState,
} from "$lib/types/workspace";

export type WorkspaceState = {
  workspace: Workspace | null;
  childrenByPath: Record<string, TreeNode[]>;
  selectedNodeId: string | null;
  selectedPath: string | null;
  expandedPaths: Set<string>;
  loadingPaths: Set<string>;
  fullFileMode: boolean;
  openEditors: PersistedEditorState[];
  activeEditor: string | null;
  recentWorkspaces: string[];
  settings: AppSettings;
  loading: boolean;
  error: string;
  watcherWarning: string;
  gitStatuses: Record<string, GitFileStatus>;
};

const defaultSettings: AppSettings = {
  theme: "system",
  systemLightTheme: "white",
  systemDarkTheme: "nord",
  editorFontSize: 13,
  editorFontFamily: "JetBrains Mono",
  editorTabSize: 4,
  editorWordWrap: true,
  reopenLastWorkspace: true,
  experimentalMdx: false,
  defaultFullFileMode: false,
  showHiddenFiles: false,
  respectIgnoredFiles: true,
  autosave: "off",
  autosaveDelayMs: 1000,
  previewMode: "live",
  splitOrientation: "vertical",
  splitRatio: 50,
  uiZoomLevel: 0,
  keyboardShortcuts: {},
};

const initialState: WorkspaceState = {
  workspace: null,
  childrenByPath: {},
  selectedNodeId: null,
  selectedPath: null,
  expandedPaths: new Set(),
  loadingPaths: new Set(),
  fullFileMode: false,
  openEditors: [],
  activeEditor: null,
  recentWorkspaces: [],
  settings: defaultSettings,
  loading: false,
  error: "",
  watcherWarning: "",
  gitStatuses: {},
};

function parentPath(path: string): string {
  const index = path.lastIndexOf("/");
  return index < 0 ? "" : path.slice(0, index);
}

export function createWorkspaceStore(service: WorkspaceService = workspaceService) {
  const store = writable<WorkspaceState>(initialState);
  const { subscribe, set, update } = store;
  let persistTimer: ReturnType<typeof setTimeout> | null = null;

  function currentUi(): { rootId: string; state: WorkspaceUiState } | null {
    const state = get(store);
    const root = state.workspace?.roots[0];
    if (!root) return null;
    return {
      rootId: root.id,
      state: {
        initialized: true,
        expandedPaths: [...state.expandedPaths],
        selectedPath: state.selectedPath,
        fullFileMode: state.fullFileMode,
        openEditors: state.openEditors,
        activeEditor: state.activeEditor,
      },
    };
  }

  async function saveUiNow() {
    if (persistTimer) {
      clearTimeout(persistTimer);
      persistTimer = null;
    }
    const current = currentUi();
    if (current) await service.saveUiState(current.rootId, current.state);
  }

  function persistUi() {
    if (persistTimer) clearTimeout(persistTimer);
    persistTimer = setTimeout(() => {
      persistTimer = null;
      const current = currentUi();
      if (current) void service.saveUiState(current.rootId, current.state).catch(() => {});
    }, 150);
  }

  async function loadDirectory(path: string, force = false): Promise<TreeNode[]> {
    const state = get(store);
    const root = state.workspace?.roots[0];
    if (!root) return [];
    if (!force && state.childrenByPath[path]) return state.childrenByPath[path];
    update((current) => ({
      ...current,
      loadingPaths: new Set(current.loadingPaths).add(path),
      error: "",
    }));
    try {
      const current = get(store);
      const nodes = await service.listDirectory(
        root.id,
        path,
        current.fullFileMode,
        current.settings.showHiddenFiles,
        current.settings.respectIgnoredFiles,
      );
      update((current) => {
        const loadingPaths = new Set(current.loadingPaths);
        loadingPaths.delete(path);
        return {
          ...current,
          childrenByPath: {
            ...current.childrenByPath,
            [path]: nodes.map((node) => ({
              ...node,
              gitStatus:
                node.kind === "file" ? current.gitStatuses[node.relativePath] : undefined,
            })),
          },
          loadingPaths,
        };
      });
      return nodes;
    } catch (cause) {
      update((current) => {
        const loadingPaths = new Set(current.loadingPaths);
        loadingPaths.delete(path);
        return {
          ...current,
          loadingPaths,
          error: cause instanceof Error ? cause.message : String(cause),
        };
      });
      return [];
    }
  }

  async function restoreExpanded(paths: string[]) {
    for (const path of [...paths].sort((a, b) => a.split("/").length - b.split("/").length)) {
      await loadDirectory(path);
    }
  }

  async function openPath(path: string) {
    update((state) => ({ ...state, loading: true, error: "" }));
    try {
      const workspace = await service.registerRoot(path);
      const root = workspace.roots[0];
      if (!root) throw new Error("The selected folder did not produce a workspace root.");
      const ui = await service.getUiState(root.id);
      const previous = get(store);
      set({
        ...initialState,
        workspace,
        expandedPaths: new Set(ui.expandedPaths),
        selectedPath: ui.selectedPath,
        fullFileMode: ui.initialized
          ? ui.fullFileMode
          : previous.settings.defaultFullFileMode,
        openEditors: ui.openEditors,
        activeEditor: ui.activeEditor,
        recentWorkspaces: [
          root.path,
          ...previous.recentWorkspaces.filter((entry) => entry !== root.path),
        ].slice(0, 10),
        settings: previous.settings,
      });
      await loadDirectory("");
      await restoreExpanded(ui.expandedPaths);
      const selected = Object.values(get(store).childrenByPath)
        .flat()
        .find((node) => node.relativePath === ui.selectedPath);
      update((state) => ({
        ...state,
        selectedNodeId: selected?.id ?? null,
        loading: false,
      }));
      return true;
    } catch (cause) {
      update((state) => ({
        ...state,
        loading: false,
        error: cause instanceof Error ? cause.message : String(cause),
      }));
      return false;
    }
  }

  return {
    subscribe,
    async initialize() {
      try {
        const response = await settingsService.getState();
        update((state) => ({
          ...state,
          settings: response.state.settings,
          recentWorkspaces: response.state.recentWorkspaces,
        }));
        if (response.state.settings.reopenLastWorkspace && response.state.lastWorkspace) {
          await openPath(response.state.lastWorkspace);
        }
        return response;
      } catch {
        // The web development build has no Tauri backend.
        return null;
      }
    },
    async chooseAndOpen() {
      update((state) => ({ ...state, loading: true, error: "" }));
      try {
        const path = await service.chooseFolder();
        if (path) return await openPath(path);
        update((state) => ({ ...state, loading: false }));
        return false;
      } catch (cause) {
        update((state) => ({
          ...state,
          loading: false,
          error: cause instanceof Error ? cause.message : String(cause),
        }));
        return false;
      }
    },
    openPath,
    flushUi() {
      return saveUiNow();
    },
    async close() {
      const root = get(store).workspace?.roots[0];
      if (root) await service.close(root.id);
      update((state) => ({
        ...initialState,
        recentWorkspaces: state.recentWorkspaces,
        settings: state.settings,
      }));
    },
    async forgetRecent(path: string) {
      await service.forgetRecent(path);
      update((state) => ({
        ...state,
        recentWorkspaces: state.recentWorkspaces.filter((entry) => entry !== path),
      }));
    },
    select(node: TreeNode | null) {
      update((state) => ({
        ...state,
        selectedNodeId: node?.id ?? null,
        selectedPath: node?.relativePath ?? null,
      }));
      persistUi();
    },
    async toggleExpanded(node: TreeNode) {
      if (node.kind !== "folder") return;
      const state = get(store);
      const expandedPaths = new Set(state.expandedPaths);
      if (expandedPaths.has(node.relativePath)) {
        expandedPaths.delete(node.relativePath);
        update((current) => ({ ...current, expandedPaths }));
      } else {
        expandedPaths.add(node.relativePath);
        update((current) => ({ ...current, expandedPaths }));
        const children = await loadDirectory(node.relativePath);
        if (!get(store).fullFileMode && children.length === 0) {
          expandedPaths.delete(node.relativePath);
          const parent = parentPath(node.relativePath);
          update((current) => ({
            ...current,
            expandedPaths,
            childrenByPath: {
              ...current.childrenByPath,
              [parent]: (current.childrenByPath[parent] ?? []).filter(
                (entry) => entry.id !== node.id,
              ),
            },
          }));
        }
      }
      persistUi();
    },
    async refresh(path = "") {
      await loadDirectory(path, true);
    },
    async rescan() {
      const root = get(store).workspace?.roots[0];
      if (!root) return;
      await watcherService.rescan(root.id);
      const paths = Object.keys(get(store).childrenByPath);
      for (const path of paths) await loadDirectory(path, true);
    },
    async revealPath(path: string) {
      const parts = path.split("/");
      const expandedPaths = new Set(get(store).expandedPaths);
      let current = "";
      for (const part of parts.slice(0, -1)) {
        current = current ? `${current}/${part}` : part;
        expandedPaths.add(current);
        await loadDirectory(current);
      }
      const node = Object.values(get(store).childrenByPath)
        .flat()
        .find((entry) => entry.relativePath === path);
      update((state) => ({
        ...state,
        expandedPaths,
        selectedNodeId: node?.id ?? state.selectedNodeId,
        selectedPath: node?.relativePath ?? state.selectedPath,
      }));
      persistUi();
    },
    async setFullFileMode(enabled: boolean) {
      if (get(store).fullFileMode === enabled) return;
      // Re-list every folder that is currently loaded so the new mode is
      // reflected throughout the visible tree, not just at the root. Expansion
      // and selection are preserved so the toggle is a visible, in-place change.
      const loadedPaths = Object.keys(get(store).childrenByPath);
      update((state) => ({ ...state, fullFileMode: enabled }));
      for (const path of loadedPaths) {
        await loadDirectory(path, true);
      }
      if (loadedPaths.length === 0) await loadDirectory("", true);
      persistUi();
    },
    async create(parentRelativePath: string, name: string, folder: boolean) {
      const root = get(store).workspace?.roots[0];
      if (!root) return;
      await service.create(root.id, parentRelativePath, name, folder);
      await loadDirectory(parentRelativePath, true);
    },
    async rename(node: TreeNode, newName: string) {
      const root = get(store).workspace?.roots[0];
      if (!root) return;
      await service.rename(root.id, node.relativePath, newName);
      await loadDirectory(parentPath(node.relativePath), true);
    },
    async move(node: TreeNode, destinationFolder: string) {
      const root = get(store).workspace?.roots[0];
      if (!root) return;
      const oldParent = parentPath(node.relativePath);
      await service.move(root.id, node.relativePath, destinationFolder);
      await Promise.all([loadDirectory(oldParent, true), loadDirectory(destinationFolder, true)]);
    },
    async delete(node: TreeNode) {
      const root = get(store).workspace?.roots[0];
      if (!root) return;
      await service.delete(root.id, node.relativePath);
      await loadDirectory(parentPath(node.relativePath), true);
    },
    async duplicate(node: TreeNode) {
      const root = get(store).workspace?.roots[0];
      if (!root) return;
      await service.duplicate(root.id, node.relativePath);
      await loadDirectory(parentPath(node.relativePath), true);
    },
    async reveal(node: TreeNode) {
      const root = get(store).workspace?.roots[0];
      if (!root) return;
      await service.reveal(root.id, node.relativePath);
    },
    async applyFilesystemEvent(event: FilesystemEvent) {
      if (event.rootId !== get(store).workspace?.roots[0]?.id) return;
      const parents = new Set([parentPath(event.relativePath)]);
      if (event.previousRelativePath) parents.add(parentPath(event.previousRelativePath));
      for (const path of parents) {
        if (get(store).childrenByPath[path]) await loadDirectory(path, true);
      }
    },
    applyGitStatuses(files: GitFileStatus[]) {
      const statuses = Object.fromEntries(files.map((file) => [file.relativePath, file]));
      update((state) => ({
        ...state,
        gitStatuses: statuses,
        childrenByPath: Object.fromEntries(
          Object.entries(state.childrenByPath).map(([path, nodes]) => [
            path,
            nodes.map((node) => ({
              ...node,
              gitStatus: node.kind === "file" ? statuses[node.relativePath] : undefined,
            })),
          ]),
        ),
      }));
    },
    async updateSettings(settings: AppSettings) {
      const previous = get(store).settings;
      // Apply immediately so reactive UI (split divider, theme, zoom, fonts)
      // reflects the change without waiting on the disk write. Awaiting the
      // backend first left a window where derived values reverted to the
      // persisted setting — the split-divider snap-back. Persist in the
      // background and surface any write error without dropping the change.
      update((state) => ({ ...state, settings }));
      try {
        await settingsService.update(settings);
      } catch (cause) {
        update((state) => ({
          ...state,
          error: cause instanceof Error ? cause.message : String(cause),
        }));
      }
      if (
        settings.showHiddenFiles !== previous.showHiddenFiles ||
        settings.respectIgnoredFiles !== previous.respectIgnoredFiles
      ) {
        await this.rescan();
      }
    },
    setEditorSession(openEditors: PersistedEditorState[], activeEditor: string | null) {
      const current = get(store);
      const signature = JSON.stringify([openEditors, activeEditor]);
      const previousSignature = JSON.stringify([current.openEditors, current.activeEditor]);
      if (signature === previousSignature) return;
      update((state) => ({ ...state, openEditors, activeEditor }));
      persistUi();
    },
    setError(error: string) {
      update((state) => ({ ...state, error }));
    },
    setWatcherWarning(watcherWarning: string) {
      update((state) => ({ ...state, watcherWarning }));
    },
  };
}

export const workspaceStore = createWorkspaceStore();
