<script lang="ts">
  import { commandRegistry, type CommandCategory } from "$lib/services/commands";

  const categories: CommandCategory[] = ["File", "Edit", "View", "Help"];
  let open: CommandCategory | null = null;

  function commandsFor(category: CommandCategory) {
    return $commandRegistry.filter((command) => command.category === category);
  }
</script>

<nav class="menu-bar" aria-label="Application menu" onmouseleave={() => (open = null)}>
  {#each categories as category}
    <div class="menu-anchor">
      <button
        type="button"
        aria-haspopup="menu"
        aria-expanded={open === category}
        onclick={() => (open = open === category ? null : category)}
      >{category}</button>
      {#if open === category}
        <div class="app-menu" role="menu">
          {#each commandsFor(category) as command (command.id)}
            <button
              type="button"
              role="menuitem"
              disabled={!(command.enabled?.() ?? true)}
              onclick={() => {
                void commandRegistry.execute(command.id);
                open = null;
              }}
            >
              <span>{command.title}</span>
              {#if command.shortcut}<kbd>{command.shortcut}</kbd>{/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/each}
</nav>
