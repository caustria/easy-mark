<script lang="ts">
  import { get } from "svelte/store";
  import { onMount } from "svelte";
  import "$lib/styles/app.css";
  import WorkbenchShell from "$lib/components/workbench/WorkbenchShell.svelte";
  import { isDesktopRuntime } from "$lib/services/runtime";
  import { watcherService } from "$lib/services/watcher";
  import { commandRegistry, modifierLabel, shortcutMatches } from "$lib/services/commands";
  import { applyTheme } from "$lib/services/theme";
  import { documentsStore } from "$lib/stores/documents";
  import { gitStore } from "$lib/stores/git";
  import { layoutStore } from "$lib/stores/layout";
  import { overlayMode } from "$lib/stores/overlay";
  import { workspaceStore } from "$lib/stores/workspace";
  import { workspaceService } from "$lib/services/workspace";

  function canLeaveWorkspace(): boolean {
    const dirty = get(documentsStore).open.some((document) => document.dirty);
    return !dirty || window.confirm("Discard unsaved document changes and switch folders?");
  }

  async function openFolder() {
    if (!canLeaveWorkspace()) return;
    await flushWorkspaceSession();
    sessionSyncPaused = true;
    const opened = await workspaceStore.chooseAndOpen();
    if (opened) {
      documentsStore.reset();
      await restoreEditors();
    }
    sessionSyncPaused = false;
    syncEditorSession();
  }

  async function openRecent(path: string) {
    if (!canLeaveWorkspace()) return;
    await flushWorkspaceSession();
    sessionSyncPaused = true;
    const opened = await workspaceStore.openPath(path);
    if (opened) {
      documentsStore.reset();
      await restoreEditors();
    }
    sessionSyncPaused = false;
    syncEditorSession();
  }

  async function closeWorkspace() {
    if (!canLeaveWorkspace()) return;
    await flushWorkspaceSession();
    documentsStore.reset();
    await workspaceStore.close();
  }

  async function openDroppedPath(path: string) {
    const current = get(workspaceStore);
    const root = current.workspace?.roots[0];
    try {
      const dropped = await workspaceService.inspectDroppedPath(path, root?.id);
      if (dropped.kind === "folder") {
        if (canLeaveWorkspace()) await openRecent(dropped.workspacePath);
        return;
      }
      if (!dropped.relativePath) return;
      if (!root || root.path !== dropped.workspacePath) {
        if (!canLeaveWorkspace()) return;
        await flushWorkspaceSession();
        sessionSyncPaused = true;
        const opened = await workspaceStore.openPath(dropped.workspacePath);
        if (!opened) {
          sessionSyncPaused = false;
          return;
        }
        documentsStore.reset();
        sessionSyncPaused = false;
      }
      const activeRoot = get(workspaceStore).workspace?.roots[0];
      if (activeRoot) await documentsStore.open(activeRoot.id, dropped.relativePath);
      syncEditorSession();
    } catch (cause) {
      workspaceStore.setError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  function setViewMode(mode: "live" | "split" | "preview-only") {
    const settings = get(workspaceStore).settings;
    window.dispatchEvent(new Event("easy-mark-before-view-change"));
    void workspaceStore.updateSettings({ ...settings, previewMode: mode });
  }

  function adjustZoom(delta: number) {
    const settings = get(workspaceStore).settings;
    void workspaceStore.updateSettings({
      ...settings,
      uiZoomLevel: Math.max(-5, Math.min(10, settings.uiZoomLevel + delta)),
    });
  }

  function resetZoom() {
    const settings = get(workspaceStore).settings;
    void workspaceStore.updateSettings({ ...settings, uiZoomLevel: 0 });
  }

  function adjustSplitRatio(delta: number) {
    const settings = get(workspaceStore).settings;
    void workspaceStore.updateSettings({
      ...settings,
      splitRatio: Math.max(25, Math.min(75, settings.splitRatio + delta)),
    });
  }

  let sessionSyncPaused = true;

  async function flushWorkspaceSession() {
    window.dispatchEvent(new Event("easy-mark-flush-editor-state"));
    syncEditorSession();
    await workspaceStore.flushUi().catch(() => {});
  }

  async function restoreEditors() {
    const state = get(workspaceStore);
    const root = state.workspace?.roots[0];
    if (!root) return;
    await documentsStore.restore(root.id, state.openEditors, state.activeEditor);
  }

  function syncEditorSession() {
    if (sessionSyncPaused) return;
    const workspace = get(workspaceStore);
    const rootId = workspace.workspace?.roots[0]?.id;
    if (!rootId) return;
    const documents = get(documentsStore);
    const editors = documents.open
      .filter((document) => document.rootId === rootId)
      .map((document) => ({
        relativePath: document.relativePath,
        ...document.viewState,
      }));
    const activeEditor =
      documents.open.find((document) => document.id === documents.activeDocumentId)
        ?.relativePath ?? null;
    workspaceStore.setEditorSession(editors, activeEditor);
  }

  onMount(() => {
    void workspaceStore.initialize().then(async (response) => {
      if (response) layoutStore.initialize(response.state.layout);
      await restoreEditors();
      sessionSyncPaused = false;
      syncEditorSession();
    });
    let stopTheme = () => {};
    let lastTheme = "";
    const unsubscribeTheme = workspaceStore.subscribe((state) => {
      commandRegistry.setShortcutOverrides(state.settings.keyboardShortcuts);
      const themeKey = `${state.settings.theme}:${state.settings.systemLightTheme}:${state.settings.systemDarkTheme}`;
      if (themeKey !== lastTheme) {
        stopTheme();
        lastTheme = themeKey;
        stopTheme = applyTheme(
          state.settings.theme,
          state.settings.systemLightTheme,
          state.settings.systemDarkTheme,
        );
      }
      document.documentElement.style.setProperty(
        "--em-editor-font-size",
        `${state.settings.editorFontSize}px`,
      );
      document.documentElement.style.setProperty(
        "--em-editor-font-family",
        `"${state.settings.editorFontFamily.replaceAll('"', "")}", ui-monospace, monospace`,
      );
      // VS Code-style window zoom: each level scales the whole UI by 10%.
      const zoom = Math.max(0.5, Math.min(2.5, 1 + state.settings.uiZoomLevel * 0.1));
      document.documentElement.style.removeProperty("zoom");
      document.documentElement.style.setProperty("--em-ui-zoom", String(zoom));
      document.documentElement.style.setProperty("--em-ui-width", `${100 / zoom}vw`);
      document.documentElement.style.setProperty("--em-ui-height", `${100 / zoom}vh`);
    });
    const mod = modifierLabel();
    const unregisterCommands = commandRegistry.register([
      { id: "file.open-folder", title: "Open Folder…", category: "File", shortcut: `${mod}+O`, run: openFolder },
      {
        id: "file.close-folder",
        title: "Close Folder",
        category: "File",
        enabled: () => !!get(workspaceStore).workspace,
        run: closeWorkspace,
      },
      {
        id: "file.save",
        title: "Save",
        category: "File",
        shortcut: `${mod}+S`,
        enabled: () => !!get(documentsStore).activeDocumentId,
        run: () => {
          const id = get(documentsStore).activeDocumentId;
          if (id) return documentsStore.save(id);
        },
      },
      {
        id: "file.save-all",
        title: "Save All",
        category: "File",
        shortcut: `${mod}+Shift+S`,
        run: () => documentsStore.saveAll(),
      },
      {
        id: "file.close-editor",
        title: "Close Editor",
        category: "File",
        shortcut: `${mod}+W`,
        enabled: () => !!get(documentsStore).activeDocumentId,
        run: () => {
          const id = get(documentsStore).activeDocumentId;
          if (id) documentsStore.close(id);
        },
      },
      {
        id: "edit.find",
        title: "Find / Replace in Document",
        category: "Edit",
        shortcut: `${mod}+F`,
        run: () => {
          window.dispatchEvent(new Event("easy-mark-find"));
        },
      },
      {
        id: "view.commands",
        title: "Show Command Palette",
        category: "View",
        shortcut: `${mod}+Shift+P`,
        run: () => overlayMode.set("commands"),
      },
      {
        id: "view.explorer",
        title: "Toggle Explorer",
        category: "View",
        shortcut: `${mod}+Shift+E`,
        run: () => layoutStore.togglePanel("explorer"),
      },
      {
        id: "view.outline",
        title: "Toggle Outline",
        category: "View",
        shortcut: `${mod}+Shift+O`,
        run: () => layoutStore.togglePanel("outline"),
      },
      {
        id: "view.settings",
        title: "Toggle Settings",
        category: "View",
        shortcut: `${mod}+,`,
        run: () => layoutStore.togglePanel("settings"),
      },
      {
        id: "view.mode.live",
        title: "View: Live Preview",
        category: "View",
        shortcut: `${mod}+Shift+L`,
        enabled: () => !!get(documentsStore).activeDocumentId,
        run: () => setViewMode("live"),
      },
      {
        id: "view.mode.split",
        title: "View: Split",
        category: "View",
        shortcut: `${mod}+Shift+Y`,
        enabled: () => !!get(documentsStore).activeDocumentId,
        run: () => setViewMode("split"),
      },
      {
        id: "view.mode.preview",
        title: "View: Preview",
        category: "View",
        shortcut: `${mod}+Shift+M`,
        enabled: () => !!get(documentsStore).activeDocumentId,
        run: () => setViewMode("preview-only"),
      },
      {
        id: "view.toggle-panels",
        title: "Toggle All Panels",
        category: "View",
        shortcut: `${mod}+Alt+B`,
        run: () => layoutStore.toggleAllPanels(),
      },
      {
        id: "view.zoom-in",
        title: "Zoom In",
        category: "View",
        shortcut: `${mod}+=`,
        run: () => adjustZoom(1),
      },
      {
        id: "view.zoom-out",
        title: "Zoom Out",
        category: "View",
        shortcut: `${mod}+-`,
        run: () => adjustZoom(-1),
      },
      {
        id: "view.zoom-reset",
        title: "Reset Zoom",
        category: "View",
        shortcut: `${mod}+0`,
        run: resetZoom,
      },
      {
        id: "view.split-decrease",
        title: "Move Split Divider Left / Up",
        category: "View",
        shortcut: `${mod}+Shift+-`,
        enabled: () => get(workspaceStore).settings.previewMode === "split",
        run: () => adjustSplitRatio(-2),
      },
      {
        id: "view.split-increase",
        title: "Move Split Divider Right / Down",
        category: "View",
        shortcut: `${mod}+Shift+=`,
        enabled: () => get(workspaceStore).settings.previewMode === "split",
        run: () => adjustSplitRatio(2),
      },
      {
        id: "go.quick-open",
        title: "Quick Open…",
        category: "File",
        shortcut: `${mod}+P`,
        enabled: () => !!get(workspaceStore).workspace,
        run: () => overlayMode.set("quick-open"),
      },
      {
        id: "go.workspace-search",
        title: "Search Workspace…",
        category: "File",
        shortcut: `${mod}+Shift+F`,
        enabled: () => !!get(workspaceStore).workspace,
        run: () => overlayMode.set("search"),
      },
      {
        id: "scm.show",
        title: "Toggle Source Control",
        category: "Edit",
        shortcut: `${mod}+Shift+G`,
        run: () => layoutStore.togglePanel("source-control"),
      },
      {
        id: "scm.refresh",
        title: "Refresh Source Control",
        category: "Edit",
        enabled: () => !!get(workspaceStore).workspace,
        run: () => gitStore.refresh(),
      },
      {
        id: "scm.fetch",
        title: "Git: Fetch",
        category: "Edit",
        enabled: () => !!get(gitStore).repository,
        run: async () => {
          await gitStore.fetch();
        },
      },
      {
        id: "scm.pull",
        title: "Git: Pull (Fast-forward Only)",
        category: "Edit",
        enabled: () => !!get(gitStore).repository,
        run: async () => {
          await gitStore.pull();
        },
      },
      {
        id: "scm.push",
        title: "Git: Push",
        category: "Edit",
        enabled: () => !!get(gitStore).repository,
        run: async () => {
          await gitStore.push();
        },
      },
      {
        id: "help.shortcuts",
        title: "Keyboard Shortcuts",
        category: "Help",
        run: () =>
          window.alert(
            `${mod}+Shift+P  Command Palette\n${mod}+P  Quick Open\n${mod}+Shift+F  Workspace Search\n${mod}+F  Find/Replace\n${mod}+S  Save\n${mod}+Shift+S  Save All\n${mod}+W  Close Editor\n${mod}+Shift+E  Toggle Explorer\n${mod}+Shift+O  Toggle Outline\n${mod}+Shift+G  Toggle Source Control\n${mod}+,  Toggle Settings\n${mod}+Alt+B  Toggle All Panels\n${mod}+Shift+L / Y / M  View: Live / Split / Preview\n${mod}+Shift+- / ${mod}+Shift+=  Move Split Divider\n${mod}+= / ${mod}+- / ${mod}+0  Zoom In / Out / Reset\nF7 / Shift+F7  Next / Previous Git Change`,
          ),
      },
    ]);
    const handleShortcut = (event: KeyboardEvent) => {
      // All keyboard commands currently require a primary modifier. Driving the
      // match from each command's `shortcut` string keeps a single source of
      // truth for the binding, its menu/tooltip label, and (later) user remaps.
      const match = commandRegistry.all().find((command) => shortcutMatches(command.shortcut, event));
      if (match) {
        event.preventDefault();
        void commandRegistry.execute(match.id);
      }
    };
    window.addEventListener("keydown", handleShortcut);
    let lastRevealedDocumentId: string | null = null;
    const unsubscribeDocuments = documentsStore.subscribe((state) => {
      const active = state.open.find((document) => document.id === state.activeDocumentId);
      if (active && active.id !== lastRevealedDocumentId) {
        lastRevealedDocumentId = active.id;
        void workspaceStore.revealPath(active.relativePath);
      }
      syncEditorSession();
    });
    if (!isDesktopRuntime()) return unsubscribeDocuments;
    let unlisten: (() => void) | undefined;
    let unlistenClose: (() => void) | undefined;
    let unlistenWatcher: (() => void) | undefined;
    let unlistenWatcherErrors: (() => void) | undefined;
    void watcherService
      .subscribe((event) => {
        void workspaceStore.applyFilesystemEvent(event);
        void documentsStore.applyFilesystemEvent(event);
        gitStore.applyFilesystemEvent(event);
      })
      .then((stop) => (unlistenWatcher = stop));
    void watcherService
      .subscribeErrors((message) => workspaceStore.setWatcherWarning(message))
      .then((stop) => (unlistenWatcherErrors = stop));
    let watchedRootId: string | null = null;
    const unsubscribeWorkspace = workspaceStore.subscribe((state) => {
      const rootId = state.workspace?.roots[0]?.id ?? null;
      if (rootId === watchedRootId) return;
      if (watchedRootId) void watcherService.stop(watchedRootId);
      watchedRootId = rootId;
      gitStore.setRoot(rootId);
      if (rootId) {
        void watcherService
          .start(rootId)
          .then(() => workspaceStore.setWatcherWarning(""))
          .catch((cause) => {
            workspaceStore.setWatcherWarning(`Filesystem watcher unavailable: ${String(cause)}`);
          });
      } else {
        workspaceStore.setWatcherWarning("");
      }
    });
    const unsubscribeGit = gitStore.subscribe((state) => {
      workspaceStore.applyGitStatuses(state.repository?.files ?? []);
    });
    void import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
      const currentWindow = getCurrentWindow();
      unlisten = await currentWindow.onDragDropEvent(async (event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          document.documentElement.dataset.fileDrop = "active";
          return;
        }
        delete document.documentElement.dataset.fileDrop;
        if (event.payload.type !== "drop") return;
        for (const path of event.payload.paths) await openDroppedPath(path);
      });
      unlistenClose = await currentWindow.onCloseRequested(async (event) => {
        event.preventDefault();
        if (!canLeaveWorkspace()) return;
        await flushWorkspaceSession();
        await currentWindow.destroy();
      });
    });
    return () => {
      unsubscribeDocuments();
      unregisterCommands();
      unsubscribeTheme();
      stopTheme();
      window.removeEventListener("keydown", handleShortcut);
      unsubscribeWorkspace();
      unsubscribeGit();
      if (watchedRootId) void watcherService.stop(watchedRootId);
      gitStore.setRoot(null);
      unlisten?.();
      unlistenClose?.();
      unlistenWatcher?.();
      unlistenWatcherErrors?.();
    };
  });
</script>

<svelte:head>
  <meta
    name="description"
    content="Easy Mark is a desktop workspace for Markdown, MDX, HTML, and text documents."
  />
</svelte:head>

<WorkbenchShell
  workspace={$workspaceStore.workspace}
  opening={$workspaceStore.loading}
  error={$workspaceStore.error}
  warning={$workspaceStore.watcherWarning}
  recentWorkspaces={$workspaceStore.recentWorkspaces}
  onOpen={openFolder}
  onOpenRecent={openRecent}
  onForgetRecent={(path) => workspaceStore.forgetRecent(path)}
  onCloseWorkspace={closeWorkspace}
/>
