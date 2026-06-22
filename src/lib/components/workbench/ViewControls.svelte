<script lang="ts">
  // The global view-mode control (Live / Source / Split / Preview) plus the
  // split orientation/ratio options, shown in the top bar (Phase 19). The mode
  // is a single global setting shared by every open document. Renders nothing
  // when no document is open or a Git diff is showing.
  import { commandRegistry } from "$lib/services/commands";
  import { documentsStore } from "$lib/stores/documents";
  import { gitStore } from "$lib/stores/git";
  import { workspaceStore } from "$lib/stores/workspace";
  import type { AppSettings, PreviewMode } from "$lib/types/settings";

  const modeCommand: Record<string, string> = {
    live: "view.mode.live",
    split: "view.mode.split",
    "preview-only": "view.mode.preview",
  };

  function update(patch: Partial<AppSettings>) {
    void workspaceStore.updateSettings({ ...$workspaceStore.settings, ...patch });
  }

  function setMode(mode: PreviewMode) {
    window.dispatchEvent(new Event("easy-mark-before-view-change"));
    update({ previewMode: mode });
  }

  $: active =
    $documentsStore.open.find((document) => document.id === $documentsStore.activeDocumentId) ??
    null;
  $: isMarkdownDoc = !!active && (active.format === "markdown" || active.format === "mdx");
  $: previewMode = $workspaceStore.settings.previewMode;
  $: effectiveMode = previewMode === "live" && !isMarkdownDoc ? "split" : previewMode;
  $: shortcuts = Object.fromEntries(
    Object.entries(modeCommand).map(([mode, id]) => [
      mode,
      $commandRegistry.find((command) => command.id === id)?.shortcut ?? "",
    ]),
  ) as Record<string, string>;

  function tip(label: string, mode: string): string {
    return shortcuts[mode] ? `${label}  ${shortcuts[mode]}` : label;
  }
</script>

{#if active && !$gitStore.diffSelection}
  <div class="view-mode-controls">
    <div class="view-mode-segments" role="group" aria-label="Editor view mode">
      {#if isMarkdownDoc}
        <button
          type="button"
          class:active={previewMode === "live"}
          aria-pressed={previewMode === "live"}
          title={tip("Live preview", "live")}
          onclick={() => setMode("live")}
        >Live</button>
      {/if}
      <button
        type="button"
        class:active={effectiveMode === "split"}
        aria-pressed={effectiveMode === "split"}
        title={tip("Split", "split")}
        onclick={() => setMode("split")}
      >Split</button>
      <button
        type="button"
        class:active={effectiveMode === "preview-only"}
        aria-pressed={effectiveMode === "preview-only"}
        title={tip("Preview", "preview-only")}
        onclick={() => setMode("preview-only")}
      >Preview</button>
    </div>
    {#if effectiveMode === "split"}
      <button
        class="split-orientation"
        type="button"
        title="Toggle split orientation"
        onclick={() =>
          update({
            splitOrientation:
              $workspaceStore.settings.splitOrientation === "vertical"
                ? "horizontal"
                : "vertical",
          })}
      >
        {$workspaceStore.settings.splitOrientation === "vertical" ? "Side by side" : "Stacked"}
      </button>
    {/if}
  </div>
{/if}
