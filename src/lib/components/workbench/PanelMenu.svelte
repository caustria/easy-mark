<script lang="ts">
  import type { DockEdge, PanelId } from "$lib/types/layout";

  export let panelId: PanelId;
  export let currentEdge: DockEdge;
  export let x = 0;
  export let y = 0;
  export let onMove: (panelId: PanelId, edge: DockEdge) => void;
  export let onHide: (panelId: PanelId) => void;
  export let onClose: () => void;

  const edges: { id: DockEdge; label: string }[] = [
    { id: "left", label: "Left" },
    { id: "right", label: "Right" },
    { id: "top", label: "Top" },
    { id: "bottom", label: "Bottom" },
  ];
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && onClose()} onclick={onClose} />

<div
  class="panel-menu"
  role="menu"
  tabindex="-1"
  aria-label="Panel placement"
  style={`left:${x}px;top:${y}px`}
  onclick={(event) => event.stopPropagation()}
  onkeydown={(event) => event.stopPropagation()}
>
  <div class="panel-menu-label">Move panel</div>
  {#each edges as edge}
    <button
      type="button"
      role="menuitemradio"
      aria-checked={currentEdge === edge.id}
      onclick={() => {
        onMove(panelId, edge.id);
        onClose();
      }}
    >
      <span>{edge.label}</span>
      {#if currentEdge === edge.id}<span aria-hidden="true">✓</span>{/if}
    </button>
  {/each}
  <div class="panel-menu-separator"></div>
  <button
    type="button"
    role="menuitem"
    onclick={() => {
      onHide(panelId);
      onClose();
    }}
  >
    Hide panel
  </button>
</div>
