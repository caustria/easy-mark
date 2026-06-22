<script lang="ts">
  export let opening = false;
  export let error = "";
  export let recentWorkspaces: string[] = [];
  export let onOpen: () => void;
  export let onOpenRecent: (path: string) => void;
  export let onForgetRecent: (path: string) => void;
</script>

<section class="start-view" aria-labelledby="start-title">
  <div class="mark" aria-hidden="true">✓</div>
  <p class="eyebrow">Easy Mark</p>
  <h1 id="start-title">Open a folder to begin</h1>
  <p class="description">
    Browse Markdown, MDX, HTML, and text documents from a local workspace.
  </p>
  <button class="primary-button" type="button" onclick={onOpen} disabled={opening}>
    {opening ? "Opening…" : "Open Folder…"}
  </button>
  {#if recentWorkspaces.length}
    <div class="recent-workspaces">
      <h2>Recent folders</h2>
      {#each recentWorkspaces as path}
        <div class="recent-row">
          <button type="button" title={path} onclick={() => onOpenRecent(path)}>{path}</button>
          <button
            class="recent-remove"
            type="button"
            aria-label={`Remove ${path} from recent folders`}
            onclick={() => onForgetRecent(path)}
          >×</button>
        </div>
      {/each}
    </div>
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</section>
