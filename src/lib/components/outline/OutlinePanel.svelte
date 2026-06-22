<script lang="ts">
  import { analysisStore, editorCursorOffset, navigateToHeading } from "$lib/stores/analysis";
  import type { DocumentHeading } from "$lib/types/analysis";

  type OutlineRow = { heading: DocumentHeading; depth: number };
  let filter = "";
  let collapsed = new Set<string>();

  function flatten(
    headings: DocumentHeading[],
    collapsedSlugs: Set<string>,
    depth = 0,
    query = "",
  ): OutlineRow[] {
    const rows: OutlineRow[] = [];
    for (const heading of headings) {
      const childRows = flatten(heading.children, collapsedSlugs, depth + 1, query);
      const matches = !query || heading.text.toLowerCase().includes(query) || childRows.length > 0;
      if (!matches) continue;
      rows.push({ heading, depth });
      if (!collapsedSlugs.has(heading.slug) || query) rows.push(...childRows);
    }
    return rows;
  }

  function toggle(slug: string) {
    const next = new Set(collapsed);
    if (next.has(slug)) next.delete(slug);
    else next.add(slug);
    collapsed = next;
  }

  function collapseAll() {
    collapsed = new Set(allHeadings.map((heading) => heading.slug));
  }

  function expandAll() {
    collapsed = new Set();
  }

  function collect(headings: DocumentHeading[]): DocumentHeading[] {
    return headings.flatMap((heading) => [heading, ...collect(heading.children)]);
  }

  $: allHeadings = collect($analysisStore.headings);
  // Pass both values explicitly so Svelte invalidates the row list when a
  // chevron changes. Reads hidden inside `flatten` are not tracked.
  $: rows = flatten($analysisStore.headings, collapsed, 0, filter.trim().toLowerCase());
  $: activeSlug =
    allHeadings
      .filter((heading) => heading.offset <= $editorCursorOffset)
      .sort((left, right) => right.offset - left.offset)[0]?.slug ?? null;
</script>

<div class="outline-toolbar">
  <input bind:value={filter} type="search" placeholder="Filter headings" aria-label="Filter headings" />
  <button type="button" onclick={expandAll} title="Expand all">+</button>
  <button type="button" onclick={collapseAll} title="Collapse all">−</button>
</div>

{#if $analysisStore.loading}
  <p class="panel-empty">Updating outline…</p>
{:else if $analysisStore.error}
  <p class="error">{$analysisStore.error}</p>
{:else if rows.length}
  <div class="outline-tree" role="tree" aria-label="Document headings">
    {#each rows as row (row.heading.slug)}
      <div
        class="outline-row"
        class:active={row.heading.slug === activeSlug}
        role="treeitem"
        aria-level={row.depth + 1}
        aria-selected={row.heading.slug === activeSlug}
        style={`padding-left:${8 + row.depth * 14}px`}
      >
        {#if row.heading.children.length}
          <button
            class="outline-toggle"
            type="button"
            aria-label={`${collapsed.has(row.heading.slug) ? "Expand" : "Collapse"} ${row.heading.text}`}
            onclick={() => toggle(row.heading.slug)}
          >{collapsed.has(row.heading.slug) ? "›" : "⌄"}</button>
        {:else}
          <span class="outline-toggle" aria-hidden="true"></span>
        {/if}
        <button
          class="outline-link"
          type="button"
          title={`Line ${row.heading.line}: ${row.heading.text}`}
          onclick={() => navigateToHeading(row.heading.offset, row.heading.slug)}
        >
          <span>{row.heading.text || "(untitled)"}</span>
          <small>{row.heading.line}</small>
        </button>
      </div>
    {/each}
  </div>
{:else}
  <p class="panel-empty">No headings in the active document.</p>
{/if}
