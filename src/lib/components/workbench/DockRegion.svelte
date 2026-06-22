<script lang="ts">
  import type { DockEdge, PanelId, PanelPlacement } from "$lib/types/layout";
  import PanelHost from "./PanelHost.svelte";
  import { panelDefinition } from "./panelRegistry";

  export let edge: DockEdge;
  export let panels: PanelPlacement[] = [];
  export let activePanelId: PanelId;
  export let onActivate: (edge: DockEdge, panelId: PanelId) => void;
  export let onMenu: (event: MouseEvent, panelId: PanelId, edge: DockEdge) => void;

  $: activePanel =
    panels.find((panel) => panel.panelId === activePanelId) ?? panels[0] ?? null;
</script>

{#if activePanel}
  <section class={`dock-region dock-${edge}`} aria-label={`${edge} dock`}>
    <div class="dock-tabs" role="tablist" aria-label={`${edge} panels`}>
      {#each panels as panel}
        {@const definition = panelDefinition(panel.panelId)}
        <button
          type="button"
          role="tab"
          aria-selected={activePanel.panelId === panel.panelId}
          class:active={activePanel.panelId === panel.panelId}
          onclick={() => onActivate(edge, panel.panelId)}
          oncontextmenu={(event) => {
            event.preventDefault();
            onMenu(event, panel.panelId, edge);
          }}
          title={`${definition.label} — right-click to move`}
        >
          <span aria-hidden="true">{definition.glyph}</span>
          <span>{definition.label}</span>
        </button>
      {/each}
      <button
        class="dock-menu-button"
        type="button"
        aria-label={`Move or hide ${panelDefinition(activePanel.panelId).label}`}
        title="Move or hide panel"
        onclick={(event) => onMenu(event, activePanel.panelId, edge)}
      >
        ⋯
      </button>
    </div>
    <div
      class="dock-panel-content"
      role="tabpanel"
      aria-label={panelDefinition(activePanel.panelId).label}
    >
      <PanelHost
        panelId={activePanel.panelId}
      />
    </div>
  </section>
{/if}
