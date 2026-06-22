<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { get } from "svelte/store";
  import { commandRegistry } from "$lib/services/commands";
  import { searchService } from "$lib/services/search";
  import { documentNavigation } from "$lib/stores/analysis";
  import { documentsStore } from "$lib/stores/documents";
  import { overlayMode } from "$lib/stores/overlay";
  import { workspaceStore } from "$lib/stores/workspace";
  import type { WorkspaceSearchMatch } from "$lib/types/search";

  let query = "";
  let input: HTMLInputElement;
  let resultsEl: HTMLDivElement | undefined;
  let results: WorkspaceSearchMatch[] = [];
  let cursor: number | null = null;
  let loading = false;
  let error = "";
  let allTextFiles = false;
  let requestId = "";
  let timer: ReturnType<typeof setTimeout> | null = null;

  $: commands = $commandRegistry.filter((command) =>
      `${command.category} ${command.title}`.toLowerCase().includes(query.trim().toLowerCase()),
    );

  // The currently navigable list (commands or search results). Selection resets
  // to the top whenever the list changes; arrow keys then move within it.
  $: activeList = $overlayMode === "commands" ? commands : results;
  $: resetCursor(activeList);
  $: if (cursor !== null) scrollActiveIntoView();

  function resetCursor(list: unknown[]) {
    cursor = list.length ? 0 : null;
  }

  function scrollActiveIntoView() {
    void tick().then(() =>
      resultsEl
        ?.querySelector(`[data-index="${cursor}"]`)
        ?.scrollIntoView({ block: "nearest" }),
    );
  }

  function activateAt(index: number) {
    if ($overlayMode === "commands") {
      const command = commands[index];
      if (command && (command.enabled?.() ?? true)) {
        void commandRegistry.execute(command.id);
        close();
      }
    } else {
      const result = results[index];
      if (result) void openResult(result);
    }
  }

  $: if ($overlayMode) {
    query = "";
    results = [];
    cursor = null;
    error = "";
    void tick().then(() => input?.focus());
  }

  $: if (($overlayMode === "quick-open" || $overlayMode === "search") && query.trim()) {
    scheduleSearch();
  } else if ($overlayMode !== "commands") {
    results = [];
    cursor = null;
  }

  function close() {
    if (requestId) void searchService.cancel(requestId);
    overlayMode.set(null);
  }

  function scheduleSearch() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => void runSearch(0, false), 140);
  }

  async function runSearch(nextCursor: number, append: boolean) {
    const root = get(workspaceStore).workspace?.roots[0];
    if (!root || !query.trim()) return;
    if (requestId) void searchService.cancel(requestId);
    requestId = crypto.randomUUID();
    loading = true;
    error = "";
    try {
      const page = await searchService.search({
        requestId,
        rootId: root.id,
        query,
        allTextFiles,
        includeHidden: get(workspaceStore).settings.showHiddenFiles,
        respectIgnored: get(workspaceStore).settings.respectIgnoredFiles,
        cursor: nextCursor,
        limit: 100,
        filenamesOnly: $overlayMode === "quick-open",
      });
      if (page.requestId !== requestId) return;
      results = append ? [...results, ...page.results] : page.results;
      cursor = page.nextCursor;
      if (page.truncated) error = "Search reached its safety budget; refine the query.";
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      loading = false;
    }
  }

  async function openResult(result: WorkspaceSearchMatch) {
    const root = get(workspaceStore).workspace?.roots[0];
    if (!root) return;
    const extension = result.relativePath.split(".").at(-1)?.toLowerCase();
    const supported = ["md", "markdown", "mdx", "html", "htm", "txt"].includes(extension ?? "");
    if (allTextFiles && !supported) await documentsStore.openAsText(root.id, result.relativePath);
    else await documentsStore.open(root.id, result.relativePath);
    workspaceStore.revealPath(result.relativePath);
    documentNavigation.set({
      offset: result.offset,
      slug: `search-${result.line}-${result.column}`,
      nonce: Date.now(),
    });
    close();
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      if (activeList.length) cursor = ((cursor ?? -1) + 1) % activeList.length;
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (activeList.length) cursor = ((cursor ?? 0) - 1 + activeList.length) % activeList.length;
    } else if (event.key === "Enter") {
      event.preventDefault();
      activateAt(cursor ?? 0);
    }
  }

  onDestroy(() => {
    if (timer) clearTimeout(timer);
    if (requestId) void searchService.cancel(requestId);
  });
</script>

{#if $overlayMode}
  <div
    class="overlay-scrim"
    role="presentation"
    onclick={(event) => {
      if (event.target === event.currentTarget) close();
    }}
  >
    <div
      class="command-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={$overlayMode === "commands"
        ? "Command palette"
        : $overlayMode === "quick-open"
          ? "Quick open"
          : "Workspace search"}
    >
      <header>
        <strong>
          {$overlayMode === "commands"
            ? "Command Palette"
            : $overlayMode === "quick-open"
              ? "Quick Open"
              : "Search Workspace"}
        </strong>
        <button type="button" aria-label="Close" onclick={close}>×</button>
      </header>
      <input
        bind:this={input}
        bind:value={query}
        type="search"
        placeholder={$overlayMode === "commands"
          ? "Type a command"
          : $overlayMode === "quick-open"
            ? "Type a filename"
            : "Search file contents"}
        onkeydown={handleKeydown}
      />
      {#if $overlayMode === "search"}
        <label class="search-option">
          <input bind:checked={allTextFiles} type="checkbox" onchange={scheduleSearch} />
          Include all text files
        </label>
      {/if}
      <div class="overlay-results" bind:this={resultsEl}>
        {#if $overlayMode === "commands"}
          {#each commands as command, index (command.id)}
            <button
              type="button"
              data-index={index}
              class:active={index === cursor}
              disabled={!(command.enabled?.() ?? true)}
              onclick={() => {
                void commandRegistry.execute(command.id);
                close();
              }}
            >
              <span><small>{command.category}</small>{command.title}</span>
              {#if command.shortcut}<kbd>{command.shortcut}</kbd>{/if}
            </button>
          {/each}
        {:else}
          {#each results as result, index (`${result.relativePath}:${result.line}:${result.column}`)}
            <button
              type="button"
              data-index={index}
              class:active={index === cursor}
              onclick={() => openResult(result)}
            >
              <span>
                <strong>{result.relativePath}</strong>
                {#if $overlayMode === "search"}<small>{result.preview}</small>{/if}
              </span>
              {#if $overlayMode === "search"}<kbd>{result.line}:{result.column}</kbd>{/if}
            </button>
          {/each}
          {#if cursor !== null}
            <button
              class="load-more"
              type="button"
              disabled={loading}
              onclick={() => runSearch(cursor!, true)}
            >Load more results</button>
          {/if}
        {/if}
        {#if loading}<p role="status">Searching…</p>{/if}
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        {#if !loading && query && $overlayMode !== "commands" && !results.length}
          <p>No matches.</p>
        {/if}
      </div>
    </div>
  </div>
{/if}
