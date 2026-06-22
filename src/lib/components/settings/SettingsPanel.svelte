<script lang="ts">
  import { layoutStore } from "$lib/stores/layout";
  import { themes } from "$lib/services/theme";
  import { commandRegistry, shortcutFromEvent } from "$lib/services/commands";
  import { workspaceStore } from "$lib/stores/workspace";
  import type { DockEdge } from "$lib/types/layout";
  import type { AppSettings } from "$lib/types/settings";

  function update(patch: Partial<AppSettings>) {
    void workspaceStore.updateSettings({ ...$workspaceStore.settings, ...patch });
  }

  let shortcutMenuOpen = false;

  function setShortcut(commandId: string, shortcut: string) {
    update({
      keyboardShortcuts: {
        ...$workspaceStore.settings.keyboardShortcuts,
        [commandId]: shortcut,
      },
    });
  }

  function resetShortcut(commandId: string) {
    const shortcuts = { ...$workspaceStore.settings.keyboardShortcuts };
    delete shortcuts[commandId];
    update({ keyboardShortcuts: shortcuts });
  }

  function recordShortcut(event: KeyboardEvent, commandId: string) {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Backspace" || event.key === "Delete") {
      setShortcut(commandId, "");
      return;
    }
    const shortcut = shortcutFromEvent(event);
    if (shortcut) setShortcut(commandId, shortcut);
  }
</script>

<div class="settings-list">
  <p class="settings-scope">Global settings</p>
  <label class="setting-row">
    <span>Theme</span>
    <select
      value={$workspaceStore.settings.theme}
      onchange={(event) =>
        update({ theme: (event.currentTarget as HTMLSelectElement).value as AppSettings["theme"] })}
    >
      <option value="system">Follow system</option>
      {#each themes as theme}
        <option value={theme.id}>{theme.label}</option>
      {/each}
    </select>
  </label>
  {#if $workspaceStore.settings.theme === "system"}
    <label class="setting-row">
      <span>System light theme</span>
      <select
        value={$workspaceStore.settings.systemLightTheme}
        onchange={(event) =>
          update({
            systemLightTheme: event.currentTarget.value as AppSettings["systemLightTheme"],
          })}
      >
        {#each themes.filter((theme) => !theme.dark) as theme}
          <option value={theme.id}>{theme.label}</option>
        {/each}
      </select>
    </label>
    <label class="setting-row">
      <span>System dark theme</span>
      <select
        value={$workspaceStore.settings.systemDarkTheme}
        onchange={(event) =>
          update({
            systemDarkTheme: event.currentTarget.value as AppSettings["systemDarkTheme"],
          })}
      >
        {#each themes.filter((theme) => theme.dark) as theme}
          <option value={theme.id}>{theme.label}</option>
        {/each}
      </select>
    </label>
  {/if}
  <label class="setting-row">
    <span>Editor font</span>
    <input
      value={$workspaceStore.settings.editorFontFamily}
      onchange={(event) => update({ editorFontFamily: event.currentTarget.value.trim() })}
    />
  </label>
  <label class="setting-row">
    <span>Font size</span>
    <input
      type="number"
      min="9"
      max="32"
      value={$workspaceStore.settings.editorFontSize}
      onchange={(event) => update({ editorFontSize: Number(event.currentTarget.value) })}
    />
  </label>
  <label class="setting-row">
    <span>Tab size</span>
    <input
      type="number"
      min="1"
      max="16"
      value={$workspaceStore.settings.editorTabSize}
      onchange={(event) => update({ editorTabSize: Number(event.currentTarget.value) })}
    />
  </label>
  <label class="setting-row setting-toggle">
    <span>Word wrap</span>
    <input
      type="checkbox"
      checked={$workspaceStore.settings.editorWordWrap}
      onchange={(event) => update({ editorWordWrap: event.currentTarget.checked })}
    />
  </label>
  <div class="setting-row">
    <span>Keyboard shortcuts</span>
    <button type="button" onclick={() => (shortcutMenuOpen = true)}>Edit Hotkeys…</button>
  </div>
  <label class="setting-row setting-toggle">
    <span>Reopen last workspace</span>
    <input
      type="checkbox"
      checked={$workspaceStore.settings.reopenLastWorkspace}
      onchange={(event) => update({ reopenLastWorkspace: event.currentTarget.checked })}
    />
  </label>
  <label class="setting-row setting-toggle">
    <span>Experimental MDX</span>
    <input
      type="checkbox"
      checked={$workspaceStore.settings.experimentalMdx}
      onchange={(event) => update({ experimentalMdx: event.currentTarget.checked })}
    />
  </label>

  <p class="settings-scope">Workspace defaults</p>
  <label class="setting-row">
    <span>Explorer mode</span>
    <select
      value={$workspaceStore.settings.defaultFullFileMode ? "full" : "documents"}
      onchange={(event) => update({ defaultFullFileMode: event.currentTarget.value === "full" })}
    >
      <option value="documents">Documents only</option>
      <option value="full">All files</option>
    </select>
  </label>
  <label class="setting-row setting-toggle">
    <span>Show hidden files</span>
    <input
      type="checkbox"
      checked={$workspaceStore.settings.showHiddenFiles}
      onchange={(event) => update({ showHiddenFiles: event.currentTarget.checked })}
    />
  </label>
  <label class="setting-row setting-toggle">
    <span>Respect ignored files</span>
    <input
      type="checkbox"
      checked={$workspaceStore.settings.respectIgnoredFiles}
      onchange={(event) => update({ respectIgnoredFiles: event.currentTarget.checked })}
    />
  </label>
  <label class="setting-row">
    <span>Autosave</span>
    <select
      value={$workspaceStore.settings.autosave}
      onchange={(event) =>
        update({ autosave: event.currentTarget.value as AppSettings["autosave"] })}
    >
      <option value="off">Off</option>
      <option value="after-delay">After delay</option>
    </select>
  </label>
  {#if $workspaceStore.settings.autosave === "after-delay"}
    <label class="setting-row">
      <span>Autosave delay</span>
      <select
        value={$workspaceStore.settings.autosaveDelayMs}
        onchange={(event) => update({ autosaveDelayMs: Number(event.currentTarget.value) })}
      >
        <option value="500">0.5 seconds</option>
        <option value="1000">1 second</option>
        <option value="2000">2 seconds</option>
        <option value="5000">5 seconds</option>
      </select>
    </label>
  {/if}
  <label class="setting-row">
    <span>Preview mode</span>
    <select
      value={$workspaceStore.settings.previewMode}
      onchange={(event) => {
        window.dispatchEvent(new Event("easy-mark-before-view-change"));
        update({ previewMode: event.currentTarget.value as AppSettings["previewMode"] });
      }}
    >
      <option value="live">Live preview (Markdown)</option>
      <option value="split">Split</option>
      <option value="preview-only">Preview only</option>
    </select>
  </label>
  <label class="setting-row">
    <span>Split direction</span>
    <select
      value={$workspaceStore.settings.splitOrientation}
      onchange={(event) =>
        update({
          splitOrientation: event.currentTarget.value as AppSettings["splitOrientation"],
        })}
    >
      <option value="vertical">Side by side</option>
      <option value="horizontal">Stacked</option>
    </select>
  </label>

  <p class="settings-scope">Panel placement</p>
  {#each $layoutStore.panels as panel (panel.panelId)}
    <label class="setting-row">
      <span>{panel.panelId}</span>
      <select
        value={panel.edge}
        onchange={(event) =>
          layoutStore.movePanel(panel.panelId, event.currentTarget.value as DockEdge)}
      >
        <option value="left">Left</option>
        <option value="right">Right</option>
        <option value="top">Top</option>
        <option value="bottom">Bottom</option>
      </select>
    </label>
  {/each}
</div>

{#if shortcutMenuOpen}
  <div class="settings-dialog-scrim" role="presentation" onclick={() => (shortcutMenuOpen = false)}>
    <div
      class="shortcut-editor"
      role="dialog"
      tabindex="-1"
      aria-modal="true"
      aria-labelledby="shortcut-editor-title"
      onclick={(event) => event.stopPropagation()}
      onkeydown={(event) => {
        if (event.key === "Escape") shortcutMenuOpen = false;
      }}
    >
      <header>
        <div>
          <h2 id="shortcut-editor-title">Keyboard shortcuts</h2>
          <p>Focus a shortcut field and press the new key combination. Backspace disables it.</p>
        </div>
        <button type="button" onclick={() => (shortcutMenuOpen = false)}>Close</button>
      </header>
      <div class="shortcut-list">
        {#each $commandRegistry.filter((command) => command.defaultShortcut) as command (command.id)}
          <label>
            <span>{command.title}</span>
            <input
              readonly
              value={command.shortcut ?? "Disabled"}
              aria-label={`Shortcut for ${command.title}`}
              onkeydown={(event) => recordShortcut(event, command.id)}
            />
            <button
              type="button"
              disabled={!(command.id in $workspaceStore.settings.keyboardShortcuts)}
              onclick={() => resetShortcut(command.id)}
            >Reset</button>
          </label>
        {/each}
      </div>
    </div>
  </div>
{/if}
