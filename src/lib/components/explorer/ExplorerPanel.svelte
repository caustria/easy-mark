<script lang="ts">
  import { documentsStore } from "$lib/stores/documents";
  import { workspaceStore } from "$lib/stores/workspace";
  import type { TreeNode } from "$lib/types/workspace";

  type VisibleNode = { node: TreeNode; depth: number };

  const rowHeight = 26;
  let viewportHeight = 400;
  let scrollTop = 0;
  let menu: { node: TreeNode; x: number; y: number } | null = null;
  let draggedNode: TreeNode | null = null;

  // Take the store slices as arguments so the reactive `visibleNodes`
  // statement below depends on them explicitly. Reading the store only inside
  // this helper left Svelte's legacy dependency tracker unaware of the
  // dependency, so list-changing updates (e.g. toggling "All files") did not
  // re-render the tree.
  function flatten(
    childrenByPath: Record<string, TreeNode[]>,
    expandedPaths: Set<string>,
    path = "",
    depth = 0,
  ): VisibleNode[] {
    const result: VisibleNode[] = [];
    for (const node of childrenByPath[path] ?? []) {
      result.push({ node, depth });
      if (node.kind === "folder" && expandedPaths.has(node.relativePath)) {
        result.push(...flatten(childrenByPath, expandedPaths, node.relativePath, depth + 1));
      }
    }
    return result;
  }

  function activate(node: TreeNode) {
    workspaceStore.select(node);
    if (node.kind === "folder") {
      void workspaceStore.toggleExpanded(node);
    } else if (node.selectable) {
      void documentsStore.open(node.rootId, node.relativePath);
    }
  }

  function openAsText(node: TreeNode) {
    workspaceStore.select(node);
    void documentsStore.openAsText(node.rootId, node.relativePath);
    menu = null;
  }

  function showMenu(event: MouseEvent, node: TreeNode) {
    event.preventDefault();
    event.stopPropagation();
    workspaceStore.select(node);
    menu = {
      node,
      x: Math.min(event.clientX, window.innerWidth - 210),
      y: Math.min(event.clientY, window.innerHeight - 300),
    };
  }

  async function createEntry(folder: boolean, parent = "") {
    const name = window.prompt(folder ? "Folder name" : "File name");
    if (!name) return;
    try {
      await workspaceStore.create(parent, name, folder);
    } catch (cause) {
      workspaceStore.setError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  async function rename(node: TreeNode) {
    const name = window.prompt("New name", node.name);
    if (!name || name === node.name) return;
    try {
      await workspaceStore.rename(node, name);
    } catch (cause) {
      workspaceStore.setError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  async function remove(node: TreeNode) {
    if (!window.confirm(`Move “${node.name}” to the recycle bin/trash?`)) return;
    try {
      await workspaceStore.delete(node);
    } catch (cause) {
      workspaceStore.setError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  async function duplicate(node: TreeNode) {
    try {
      await workspaceStore.duplicate(node);
    } catch (cause) {
      workspaceStore.setError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  async function copyPath(node: TreeNode) {
    await navigator.clipboard.writeText(node.relativePath);
    menu = null;
  }

  function beginDrag(event: DragEvent, node: TreeNode) {
    draggedNode = node;
    event.dataTransfer?.setData("text/plain", node.relativePath);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  }

  async function dropOn(event: DragEvent, folderPath: string) {
    event.preventDefault();
    if (!draggedNode || draggedNode.relativePath === folderPath) return;
    try {
      await workspaceStore.move(draggedNode, folderPath);
    } catch (cause) {
      workspaceStore.setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      draggedNode = null;
    }
  }

  $: visibleNodes = flatten($workspaceStore.childrenByPath, $workspaceStore.expandedPaths);
  $: start = Math.max(0, Math.floor(scrollTop / rowHeight) - 5);
  $: count = Math.ceil(viewportHeight / rowHeight) + 10;
  $: rendered = visibleNodes.slice(start, start + count);
</script>

{#if $workspaceStore.workspace}
  <div class="explorer-toolbar">
    <button type="button" title="New file" onclick={() => createEntry(false)}>+ File</button>
    <button type="button" title="New folder" onclick={() => createEntry(true)}>+ Folder</button>
    <button type="button" class="toolbar-spacer-before" title="Rescan workspace" onclick={() => workspaceStore.rescan()}>↻</button>
    <button
      type="button"
      class:active={$workspaceStore.fullFileMode}
      aria-pressed={$workspaceStore.fullFileMode}
      title={$workspaceStore.fullFileMode
        ? "Showing all files — click to show documents only"
        : "Showing documents only — click to show all files"}
      onclick={() => workspaceStore.setFullFileMode(!$workspaceStore.fullFileMode)}
    >
      All files
    </button>
  </div>
  <button
    class="root-label root-button"
    type="button"
    ondragover={(event) => event.preventDefault()}
    ondrop={(event) => dropOn(event, "")}
    onclick={() => workspaceStore.refresh()}
  >
    {$workspaceStore.workspace.roots[0]?.name}
  </button>
  <div
    class="tree-viewport"
    role="tree"
    tabindex="0"
    aria-label={`${$workspaceStore.workspace.name} files`}
    bind:clientHeight={viewportHeight}
    onscroll={(event) => (scrollTop = event.currentTarget.scrollTop)}
  >
    <div class="tree-spacer" style={`height:${visibleNodes.length * rowHeight}px`}>
      {#each rendered as item, index (item.node.id)}
        <button
          type="button"
          class="tree-row"
          class:selected={$workspaceStore.selectedNodeId === item.node.id}
          class:unsupported={!item.node.selectable}
          role="treeitem"
          aria-level={item.depth + 1}
          aria-selected={$workspaceStore.selectedNodeId === item.node.id}
          aria-expanded={item.node.kind === "folder"
            ? $workspaceStore.expandedPaths.has(item.node.relativePath)
            : undefined}
          draggable="true"
          style={`top:${(start + index) * rowHeight}px;padding-left:${10 + item.depth * 16}px`}
          onclick={() => activate(item.node)}
          ondblclick={() => {
            if (item.node.kind === "file" && item.node.selectable) workspaceStore.select(item.node);
          }}
          oncontextmenu={(event) => showMenu(event, item.node)}
          ondragstart={(event) => beginDrag(event, item.node)}
          ondragend={() => (draggedNode = null)}
          ondragover={(event) => {
            if (item.node.kind === "folder") event.preventDefault();
          }}
          ondrop={(event) => {
            if (item.node.kind === "folder") void dropOn(event, item.node.relativePath);
          }}
          title={item.node.relativePath}
        >
          <span class="tree-chevron" aria-hidden="true">
            {item.node.kind === "folder"
              ? $workspaceStore.loadingPaths.has(item.node.relativePath)
                ? "…"
                : $workspaceStore.expandedPaths.has(item.node.relativePath)
                  ? "⌄"
                  : "›"
              : "·"}
          </span>
          <span class="tree-name">{item.node.name}</span>
          {#if item.node.gitStatus}
            <span
              class={`tree-git-status tree-git-status-${
                item.node.gitStatus.worktreeStatus !== "unmodified"
                  ? item.node.gitStatus.worktreeStatus
                  : item.node.gitStatus.indexStatus
              }`}
              aria-label={`Git status ${
                item.node.gitStatus.worktreeStatus !== "unmodified"
                  ? item.node.gitStatus.worktreeStatus
                  : item.node.gitStatus.indexStatus
              }`}
            >
              {item.node.gitStatus.worktreeStatus === "untracked"
                ? "U"
                : item.node.gitStatus.worktreeStatus === "modified"
                  ? "M"
                  : item.node.gitStatus.worktreeStatus === "deleted"
                    ? "D"
                    : item.node.gitStatus.worktreeStatus === "conflicted"
                      ? "!"
                      : item.node.gitStatus.indexStatus === "added"
                        ? "A"
                        : item.node.gitStatus.indexStatus === "renamed"
                          ? "R"
                          : item.node.gitStatus.indexStatus === "deleted"
                            ? "D"
                            : "M"}
            </span>
          {/if}
        </button>
      {/each}
    </div>
  </div>

  {#if menu}
    <div
      class="explorer-context-menu"
      role="menu"
      tabindex="-1"
      style={`left:${menu.x}px;top:${menu.y}px`}
      onmouseleave={() => (menu = null)}
    >
      {#if menu.node.kind === "folder"}
        <button type="button" onclick={() => createEntry(false, menu?.node.relativePath)}>New File…</button>
        <button type="button" onclick={() => createEntry(true, menu?.node.relativePath)}>New Folder…</button>
      {:else if !menu.node.selectable}
        <button type="button" onclick={() => openAsText(menu!.node)}>Open as Text</button>
      {/if}
      <button type="button" onclick={() => rename(menu!.node)}>Rename…</button>
      <button type="button" onclick={() => duplicate(menu!.node)}>Duplicate</button>
      <button type="button" onclick={() => workspaceStore.reveal(menu!.node)}>Reveal in File Manager</button>
      <button type="button" onclick={() => copyPath(menu!.node)}>Copy Relative Path</button>
      <button type="button" onclick={() => workspaceStore.refresh(menu!.node.kind === "folder" ? menu!.node.relativePath : "")}>Refresh</button>
      <button class="danger" type="button" onclick={() => remove(menu!.node)}>Delete…</button>
    </div>
  {/if}
{:else}
  <p class="panel-empty">Open a folder to view its files.</p>
{/if}
