<script lang="ts">
  import type { DockLayout, PanelId } from "$lib/types/layout";
  import { panelRegistry } from "./panelRegistry";

  export let layout: DockLayout;
  export let onToggle: (panelId: PanelId) => void;
  export let onReset: () => void;
  export let onClose: () => void;
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && onClose()} onclick={onClose} />

<div
  class="layout-menu"
  role="menu"
  tabindex="-1"
  onclick={(event) => event.stopPropagation()}
  onkeydown={(event) => event.stopPropagation()}
>
  <div class="panel-menu-label">Panels</div>
  {#each panelRegistry as panel}
    {@const placement = layout.panels.find((item) => item.panelId === panel.id)}
    <button
      type="button"
      role="menuitemcheckbox"
      aria-checked={placement?.visible ?? false}
      onclick={() => onToggle(panel.id)}
    >
      <span>{panel.label}</span>
      {#if placement?.visible}<span aria-hidden="true">✓</span>{/if}
    </button>
  {/each}
  <div class="panel-menu-separator"></div>
  <button
    type="button"
    role="menuitem"
    onclick={() => {
      onReset();
      onClose();
    }}
  >
    Reset layout
  </button>
</div>
