<script lang="ts">
  import type { EditorDocument } from "$lib/stores/documents";

  export let open: EditorDocument[] = [];
  export let activeId: string | null = null;
  export let onActivate: (id: string) => void;
  export let onClose: (id: string) => void;
  export let onCloseOthers: (id: string) => void;
  export let onCloseAll: () => void;

  let menu: { id: string; x: number; y: number } | null = null;

  function showMenu(event: MouseEvent, id: string) {
    event.preventDefault();
    menu = {
      id,
      x: Math.min(event.clientX, window.innerWidth - 190),
      y: Math.min(event.clientY, window.innerHeight - 140),
    };
  }

  function fileName(relativePath: string): string {
    return relativePath.split("/").pop() ?? relativePath;
  }
</script>

<div class="editor-tabs" role="tablist" aria-label="Open documents">
  {#each open as document (document.id)}
    <div class="editor-tab" class:active={document.id === activeId}>
      <button
        type="button"
        role="tab"
        aria-selected={document.id === activeId}
        class="editor-tab-label"
        title={document.relativePath}
        onclick={() => onActivate(document.id)}
        oncontextmenu={(event) => showMenu(event, document.id)}
      >
        <span class="editor-tab-name">{fileName(document.relativePath)}</span>
        {#if document.dirty}
          <span class="editor-tab-dirty" aria-label="Unsaved changes">●</span>
        {/if}
      </button>
      <button
        type="button"
        class="editor-tab-close"
        aria-label={`Close ${fileName(document.relativePath)}`}
        title="Close"
        onclick={() => onClose(document.id)}
      >
        ×
      </button>
    </div>
  {/each}
</div>

{#if menu}
  <div
    class="editor-tab-menu"
    role="menu"
    tabindex="-1"
    style={`left:${menu.x}px;top:${menu.y}px`}
    onmouseleave={() => (menu = null)}
  >
    <button type="button" onclick={() => { onClose(menu!.id); menu = null; }}>Close</button>
    <button type="button" onclick={() => { onCloseOthers(menu!.id); menu = null; }}>Close Others</button>
    <button type="button" onclick={() => { onCloseAll(); menu = null; }}>Close All</button>
  </div>
{/if}
