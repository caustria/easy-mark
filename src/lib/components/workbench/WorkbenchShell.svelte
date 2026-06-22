<script lang="ts">
  import EditorHost from "$lib/components/editor/EditorHost.svelte";
  import { commandRegistry } from "$lib/services/commands";
  import { documentsStore } from "$lib/stores/documents";
  import { layoutStore } from "$lib/stores/layout";
  import type { DockEdge, PanelId, PanelPlacement } from "$lib/types/layout";
  import type { Workspace } from "$lib/types/workspace";
  import DockRegion from "./DockRegion.svelte";
  import DockSplitter from "./DockSplitter.svelte";
  import LayoutMenu from "./LayoutMenu.svelte";
  import MenuBar from "./MenuBar.svelte";
  import OverlayHost from "./OverlayHost.svelte";
  import PanelMenu from "./PanelMenu.svelte";
  import StartView from "./StartView.svelte";
  import ViewControls from "./ViewControls.svelte";
  import { panelRegistry } from "./panelRegistry";

  const lineEndingLabel: Record<string, string> = { lf: "LF", crlf: "CRLF" };
  const panelToggleCommand: Record<PanelId, string> = {
    explorer: "view.explorer",
    outline: "view.outline",
    "source-control": "scm.show",
    settings: "view.settings",
  };


  export let workspace: Workspace | null = null;
  export let opening = false;
  export let error = "";
  export let warning = "";
  export let recentWorkspaces: string[] = [];
  export let onOpen: () => void;
  export let onOpenRecent: (path: string) => void;
  export let onForgetRecent: (path: string) => void;
  export let onCloseWorkspace: () => void;

  let layoutMenuOpen = false;
  let panelMenu:
    | { panelId: PanelId; edge: DockEdge; x: number; y: number }
    | null = null;

  function visiblePanels(layout: typeof $layoutStore, edge: DockEdge): PanelPlacement[] {
    return layout.panels
      .filter((panel) => panel.edge === edge && panel.visible)
      .sort((left, right) => left.order - right.order);
  }

  function activePanel(
    layout: typeof $layoutStore,
    edge: DockEdge,
    panels: PanelPlacement[],
  ): PanelPlacement | null {
    const activeId = layout.activePanelByEdge[edge];
    return panels.find((panel) => panel.panelId === activeId) ?? panels[0] ?? null;
  }

  function showPanelMenu(event: MouseEvent, panelId: PanelId, edge: DockEdge) {
    event.stopPropagation();
    const menuWidth = 190;
    const menuHeight = 240;
    panelMenu = {
      panelId,
      edge,
      x: Math.max(8, Math.min(event.clientX, window.innerWidth - menuWidth - 8)),
      y: Math.max(8, Math.min(event.clientY, window.innerHeight - menuHeight - 8)),
    };
    layoutMenuOpen = false;
  }

  function toggleLayoutMenu(event: MouseEvent) {
    event.stopPropagation();
    layoutMenuOpen = !layoutMenuOpen;
    panelMenu = null;
  }

  $: leftPanels = visiblePanels($layoutStore, "left");
  $: rightPanels = visiblePanels($layoutStore, "right");
  $: topPanels = visiblePanels($layoutStore, "top");
  $: bottomPanels = visiblePanels($layoutStore, "bottom");
  $: leftActive = activePanel($layoutStore, "left", leftPanels);
  $: rightActive = activePanel($layoutStore, "right", rightPanels);
  $: topActive = activePanel($layoutStore, "top", topPanels);
  $: bottomActive = activePanel($layoutStore, "bottom", bottomPanels);
  $: layoutStyle = [
    `--left-size:${leftActive?.size ?? 0}px`,
    `--right-size:${rightActive?.size ?? 0}px`,
    `--top-size:${topActive?.size ?? 0}px`,
    `--bottom-size:${bottomActive?.size ?? 0}px`,
  ].join(";");
  $: activeDocument =
    $documentsStore.open.find((document) => document.id === $documentsStore.activeDocumentId) ??
    null;
  $: panelTooltips = Object.fromEntries(
    panelRegistry.map((panel) => {
      const shortcut = $commandRegistry.find(
        (command) => command.id === panelToggleCommand[panel.id],
      )?.shortcut;
      return [
        panel.id,
        shortcut ? `Toggle ${panel.label}  ${shortcut}` : `Toggle ${panel.label}`,
      ];
    }),
  ) as Record<PanelId, string>;
</script>

<div class="workbench" style={layoutStyle}>
  <header class="titlebar">
    <span class="app-name">Easy Mark</span>
    <MenuBar />
    <span class="workspace-name">{workspace?.name ?? "No folder open"}</span>
    <div class="titlebar-actions">
      <ViewControls />
      <div class="layout-menu-anchor">
        <button
          type="button"
          aria-haspopup="menu"
          aria-expanded={layoutMenuOpen}
          onclick={toggleLayoutMenu}
        >
          Layout
        </button>
        {#if layoutMenuOpen}
          <LayoutMenu
            layout={$layoutStore}
            onToggle={(panelId) => layoutStore.togglePanel(panelId)}
            onReset={() => layoutStore.reset()}
            onClose={() => (layoutMenuOpen = false)}
          />
        {/if}
      </div>
      <button type="button" onclick={onOpen} disabled={opening}>Open Folder…</button>
      {#if workspace}
        <button type="button" onclick={onCloseWorkspace}>Close Folder</button>
      {/if}
    </div>
  </header>

  <div class="workbench-body">
    <div class="dock-workspace">
      {#if topActive}
        <DockRegion
          edge="top"
          panels={topPanels}
          activePanelId={topActive.panelId}
          onActivate={(edge, panelId) => layoutStore.setActivePanel(edge, panelId)}
          onMenu={showPanelMenu}
        />
        <DockSplitter
          edge="top"
          value={topActive.size}
          onResize={(size) => layoutStore.resizePanel(topActive.panelId, size)}
        />
      {/if}

      <div class="dock-middle">
        {#if leftActive}
          <DockRegion
            edge="left"
            panels={leftPanels}
            activePanelId={leftActive.panelId}
            onActivate={(edge, panelId) => layoutStore.setActivePanel(edge, panelId)}
            onMenu={showPanelMenu}
          />
          <DockSplitter
            edge="left"
            value={leftActive.size}
            onResize={(size) => layoutStore.resizePanel(leftActive.panelId, size)}
          />
        {/if}

        <main class="editor-area">
          {#if workspace}
            <EditorHost {workspace} />
          {:else}
            <StartView
              {opening}
              {error}
              {recentWorkspaces}
              {onOpen}
              {onOpenRecent}
              {onForgetRecent}
            />
          {/if}
        </main>

        {#if rightActive}
          <DockSplitter
            edge="right"
            value={rightActive.size}
            onResize={(size) => layoutStore.resizePanel(rightActive.panelId, size)}
          />
          <DockRegion
            edge="right"
            panels={rightPanels}
            activePanelId={rightActive.panelId}
            onActivate={(edge, panelId) => layoutStore.setActivePanel(edge, panelId)}
            onMenu={showPanelMenu}
          />
        {/if}
      </div>

      {#if bottomActive}
        <DockSplitter
          edge="bottom"
          value={bottomActive.size}
          onResize={(size) => layoutStore.resizePanel(bottomActive.panelId, size)}
        />
        <DockRegion
          edge="bottom"
          panels={bottomPanels}
          activePanelId={bottomActive.panelId}
          onActivate={(edge, panelId) => layoutStore.setActivePanel(edge, panelId)}
          onMenu={showPanelMenu}
        />
      {/if}
    </div>
  </div>

  <footer class="statusbar">
    <div class="statusbar-actions" aria-label="Primary panels">
      {#each panelRegistry as panel}
        {@const placement = $layoutStore.panels.find((item) => item.panelId === panel.id)}
        {@const selected = !!placement?.visible}
        <button
          type="button"
          class:active={selected}
          aria-label={`Toggle ${panel.label}`}
          aria-pressed={selected}
          title={panelTooltips[panel.id]}
          onclick={() => layoutStore.togglePanel(panel.id)}
        >
          <span aria-hidden="true">{panel.glyph}</span>
        </button>
      {/each}
    </div>
    {#if activeDocument}
      <span class="statusbar-sep" aria-hidden="true">|</span>
      <span class="editor-status-path">{activeDocument.relativePath}</span>
      <span class="editor-status-flags">
        {#if activeDocument.externallyModified}<span class="editor-status-warn">Changed on disk</span>{/if}
        {#if activeDocument.missingOnDisk}<span class="editor-status-error">Deleted on disk</span>{/if}
        {#if activeDocument.degradedMode}<span class="editor-status-warn">Large file mode</span>{/if}
        <span>{activeDocument.dirty ? "Unsaved" : "Saved"}</span>
        <span>{activeDocument.encoding}</span>
        <span>{lineEndingLabel[activeDocument.editorConfig.endOfLine ?? activeDocument.lineEnding]}</span>
        <span class="editor-status-format">{activeDocument.format}</span>
      </span>
    {/if}
    <span class="statusbar-spacer"></span>
    {#if error || warning || $documentsStore.error}
      <span class:error={!!error || !!$documentsStore.error} class:editor-status-warn={!error && !$documentsStore.error && !!warning}>
        {error || $documentsStore.error || warning}
      </span>
    {:else}
      <span class="statusbar-workspace">{workspace ? workspace.roots[0]?.path : "No workspace"}</span>
    {/if}
    <span>Easy Mark 0.1.0</span>
  </footer>

  {#if panelMenu}
    <PanelMenu
      panelId={panelMenu.panelId}
      currentEdge={panelMenu.edge}
      x={panelMenu.x}
      y={panelMenu.y}
      onMove={(panelId, edge) => layoutStore.movePanel(panelId, edge)}
      onHide={(panelId) => layoutStore.hidePanel(panelId)}
      onClose={() => (panelMenu = null)}
    />
  {/if}
  <OverlayHost />
</div>
