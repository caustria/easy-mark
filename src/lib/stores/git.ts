import { get, writable } from "svelte/store";
import { gitService, type GitService } from "$lib/services/git";
import type { FilesystemEvent } from "$lib/types/filesystem";
import type {
  GitComparisonMode,
  GitDiffSelection,
  GitFileStatus,
  GitOperationResult,
  GitRepositoryStatus,
} from "$lib/types/git";

export type GitState = {
  rootId: string | null;
  gitAvailable: boolean;
  repository: GitRepositoryStatus | null;
  loading: boolean;
  error: string;
  lastOperation: string;
  selectedPath: string | null;
  diffSelection: GitDiffSelection | null;
  diffLoading: boolean;
};

const initialState: GitState = {
  rootId: null,
  gitAvailable: true,
  repository: null,
  loading: false,
  error: "",
  lastOperation: "",
  selectedPath: null,
  diffSelection: null,
  diffLoading: false,
};

export function createGitStore(service: GitService = gitService) {
  const store = writable<GitState>(initialState);
  const { subscribe, set, update } = store;
  let refreshTimer: ReturnType<typeof setTimeout> | undefined;
  let refreshSequence = 0;

  function errorMessage(context: string, cause: unknown) {
    const detail = cause instanceof Error ? cause.message : String(cause);
    return detail.startsWith(context) ? detail : `${context}: ${detail}`;
  }

  async function refreshSelectedDiff() {
    const state = get(store);
    const selection = state.diffSelection;
    const rootId = state.rootId;
    if (!selection || !rootId) return;
    const currentFile =
      state.repository?.files.find(
        (file) => file.relativePath === selection.file.relativePath,
      ) ?? selection.file;
    try {
      const versions = await service.fileVersions(
        rootId,
        currentFile.relativePath,
        currentFile.originalRelativePath,
      );
      if (get(store).selectedPath !== currentFile.relativePath) return;
      update((current) => ({
        ...current,
        diffSelection: { file: currentFile, versions, mode: selection.mode },
      }));
    } catch (cause) {
      if (get(store).selectedPath !== currentFile.relativePath) return;
      update((current) => ({
        ...current,
        error: errorMessage("Could not refresh the selected Git comparison", cause),
      }));
    }
  }

  // `silent` refreshes update the data without toggling the global `loading`
  // flag. Background refreshes (watcher events, post-mutation status) run
  // silently so the panel's action buttons and refresh icon do not flicker
  // between enabled/disabled on every filesystem event.
  async function refresh(options: { silent?: boolean } = {}) {
    const rootId = get(store).rootId;
    if (!rootId) return;
    const sequence = ++refreshSequence;
    if (!options.silent) update((state) => ({ ...state, loading: true, error: "" }));
    try {
      const response = await service.status(rootId);
      if (sequence !== refreshSequence || get(store).rootId !== rootId) return;
      update((state) => ({
        ...state,
        gitAvailable: response.gitAvailable,
        repository: response.repository ?? null,
        loading: false,
        error: response.error
          ? errorMessage("Could not refresh Git status", response.error)
          : "",
      }));
      await refreshSelectedDiff();
    } catch (cause) {
      if (sequence !== refreshSequence || get(store).rootId !== rootId) return;
      update((state) => ({
        ...state,
        loading: false,
        error: errorMessage("Could not refresh Git status", cause),
      }));
    }
  }

  function scheduleRefresh(delay = 180) {
    if (refreshTimer) clearTimeout(refreshTimer);
    refreshTimer = setTimeout(() => void refresh({ silent: true }), delay);
  }

  async function mutate(
    failureContext: string,
    action: (rootId: string) => Promise<GitOperationResult>,
  ): Promise<GitOperationResult | null> {
    const rootId = get(store).rootId;
    if (!rootId) return null;
    update((state) => ({ ...state, loading: true, error: "", lastOperation: "" }));
    try {
      const result = await action(rootId);
      update((state) => ({ ...state, lastOperation: result.message }));
      await refresh();
      return result;
    } catch (cause) {
      update((state) => ({
        ...state,
        loading: false,
        error: errorMessage(failureContext, cause),
      }));
      return null;
    }
  }

  return {
    subscribe,
    setRoot(rootId: string | null) {
      if (refreshTimer) clearTimeout(refreshTimer);
      refreshSequence += 1;
      set({ ...initialState, rootId });
      if (rootId) void refresh();
    },
    refresh,
    applyFilesystemEvent(event: FilesystemEvent) {
      if (event.rootId === get(store).rootId) scheduleRefresh();
    },
    stage(paths: string[]) {
      return mutate("Could not stage Git changes", (rootId) => service.stage(rootId, paths));
    },
    unstage(paths: string[]) {
      return mutate("Could not unstage Git changes", (rootId) =>
        service.unstage(rootId, paths),
      );
    },
    commit(message: string, amend = false) {
      return mutate("Could not commit Git changes", (rootId) =>
        service.commit(rootId, message, amend),
      );
    },
    discard(paths: string[]) {
      return mutate("Could not discard Git changes", (rootId) =>
        service.discard(rootId, paths),
      );
    },
    init() {
      return mutate("Could not initialize the Git repository", (rootId) =>
        service.init(rootId),
      );
    },
    checkoutBranch(branch: string, create: boolean) {
      return mutate(
        create ? "Could not create the Git branch" : "Could not switch Git branches",
        (rootId) => service.checkoutBranch(rootId, branch, create),
      );
    },
    fetch() {
      return mutate("Could not fetch from the Git remote", (rootId) =>
        service.fetch(rootId),
      );
    },
    pull() {
      return mutate("Could not pull from the Git remote", (rootId) =>
        service.pull(rootId),
      );
    },
    push() {
      return mutate("Could not push to the Git remote", (rootId) =>
        service.push(rootId),
      );
    },
    async showDiff(file: GitFileStatus, mode?: GitComparisonMode) {
      const rootId = get(store).rootId;
      if (!rootId) return;
      update((state) => ({
        ...state,
        selectedPath: file.relativePath,
        diffSelection: null,
        diffLoading: true,
        error: "",
      }));
      try {
        const versions = await service.fileVersions(
          rootId,
          file.relativePath,
          file.originalRelativePath,
        );
        if (get(store).selectedPath !== file.relativePath) return;
        const selectedMode =
          mode ??
          (file.indexStatus !== "unmodified" && file.worktreeStatus === "unmodified"
            ? "head-index"
            : "index-worktree");
        update((state) => ({
          ...state,
          diffSelection: { file, versions, mode: selectedMode },
          diffLoading: false,
        }));
      } catch (cause) {
        update((state) => ({
          ...state,
          diffLoading: false,
          error: errorMessage("Could not load the Git comparison", cause),
        }));
      }
    },
    setDiffMode(mode: GitComparisonMode) {
      update((state) => ({
        ...state,
        diffSelection: state.diffSelection ? { ...state.diffSelection, mode } : null,
      }));
    },
    clearDiff() {
      update((state) => ({
        ...state,
        selectedPath: null,
        diffSelection: null,
        diffLoading: false,
      }));
    },
  };
}

export const gitStore = createGitStore();
