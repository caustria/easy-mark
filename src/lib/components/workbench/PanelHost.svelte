<script lang="ts">
  import ExplorerPanel from "$lib/components/explorer/ExplorerPanel.svelte";
  import OutlinePanel from "$lib/components/outline/OutlinePanel.svelte";
  import SettingsPanel from "$lib/components/settings/SettingsPanel.svelte";
  import SourceControlPanel from "$lib/components/source-control/SourceControlPanel.svelte";
  import type { PanelId } from "$lib/types/layout";

  export let panelId: PanelId;
</script>

{#if panelId === "explorer"}
  <ExplorerPanel />
{:else if panelId === "outline"}
  <OutlinePanel />
{:else if panelId === "source-control"}
  <SourceControlPanel />
{:else}
  <SettingsPanel />
{/if}
