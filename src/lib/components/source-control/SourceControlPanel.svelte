<script lang="ts">
  import { documentsStore } from "$lib/stores/documents";
  import { gitStore } from "$lib/stores/git";
  import { workspaceStore } from "$lib/stores/workspace";
  import type { GitFileStatus, GitStatusCode } from "$lib/types/git";

  type ChangeGroup = {
    id: "conflicts" | "staged" | "changes" | "untracked";
    label: string;
    files: GitFileStatus[];
  };

  let commitMessage = "";
  let amend = false;
  let collapsed = new Set<string>();
  let menu: { file: GitFileStatus; group: ChangeGroup["id"]; x: number; y: number } | null =
    null;

  const statusLabels: Record<GitStatusCode, string> = {
    unmodified: "",
    added: "A",
    modified: "M",
    deleted: "D",
    renamed: "R",
    copied: "C",
    untracked: "U",
    ignored: "I",
    conflicted: "!",
  };

  function isConflict(file: GitFileStatus) {
    return file.indexStatus === "conflicted" || file.worktreeStatus === "conflicted";
  }

  function groupFiles(files: GitFileStatus[]): ChangeGroup[] {
    return [
      {
        id: "conflicts",
        label: "Merge Conflicts",
        files: files.filter(isConflict),
      },
      {
        id: "staged",
        label: "Staged Changes",
        files: files.filter(
          (file) => !isConflict(file) && file.indexStatus !== "unmodified",
        ),
      },
      {
        id: "changes",
        label: "Changes",
        files: files.filter(
          (file) =>
            !isConflict(file) &&
            !["unmodified", "untracked", "ignored"].includes(file.worktreeStatus),
        ),
      },
      {
        id: "untracked",
        label: "Untracked Files",
        files: files.filter((file) => file.worktreeStatus === "untracked"),
      },
    ];
  }

  function toggleGroup(groupId: string) {
    const next = new Set(collapsed);
    if (next.has(groupId)) next.delete(groupId);
    else next.add(groupId);
    collapsed = next;
  }

  function showMenu(event: MouseEvent, file: GitFileStatus, group: ChangeGroup["id"]) {
    event.preventDefault();
    event.stopPropagation();
    menu = {
      file,
      group,
      x: Math.max(8, Math.min(event.clientX, window.innerWidth - 205)),
      y: Math.max(8, Math.min(event.clientY, window.innerHeight - 270)),
    };
  }

  async function commit(pushAfter = false) {
    const message = commitMessage.trim();
    if (!message) return;
    const result = await gitStore.commit(message, amend);
    if (result) {
      commitMessage = "";
      amend = false;
      if (pushAfter) await gitStore.push();
    }
  }

  async function discard(file: GitFileStatus) {
    menu = null;
    const action = file.worktreeStatus === "deleted" ? "restore" : "discard changes in";
    if (!window.confirm(`Permanently ${action} “${file.relativePath}”?`)) return;
    const result = await gitStore.discard([file.relativePath]);
    if (!result) return;
    await documentsStore.reload(
      $documentsStore.open.find(
        (document) => document.relativePath === file.relativePath,
      )?.id ?? "",
    );
  }

  function openFile(file: GitFileStatus) {
    const rootId = $gitStore.rootId;
    if (!rootId || file.worktreeStatus === "deleted") return;
    void documentsStore.open(rootId, file.relativePath);
    menu = null;
  }

  function reveal(file: GitFileStatus) {
    void workspaceStore.revealPath(file.relativePath);
    menu = null;
  }

  async function copyPath(file: GitFileStatus) {
    await navigator.clipboard.writeText(file.relativePath);
    menu = null;
  }

  async function initializeRepository() {
    if (!window.confirm("Initialize a Git repository in this workspace?")) return;
    await gitStore.init();
  }

  async function changeBranch(create: boolean) {
    const branch = window.prompt(create ? "New branch name" : "Branch to switch to");
    if (!branch) return;
    await gitStore.checkoutBranch(branch, create);
  }

  $: groups = groupFiles($gitStore.repository?.files ?? []);
  $: stagedCount = groups.find((group) => group.id === "staged")?.files.length ?? 0;
  $: unstagedCount = groups
    .filter((group) => group.id !== "staged")
    .reduce((total, group) => total + group.files.length, 0);
</script>

{#if !$workspaceStore.workspace}
  <p class="panel-empty">Open a folder to use source control.</p>
{:else if !$gitStore.gitAvailable}
  <div class="scm-empty">
    <strong>Git is unavailable</strong>
    <p>Install Git and ensure the executable is available on PATH. Editing remains available.</p>
    <button type="button" onclick={() => gitStore.refresh()}>Check Again</button>
  </div>
{:else if $gitStore.error && !$gitStore.repository}
  <div class="scm-empty">
    <strong>Git status failed</strong>
    <p>{$gitStore.error}</p>
    <button type="button" onclick={() => gitStore.refresh()}>Retry</button>
  </div>
{:else if !$gitStore.repository}
  <div class="scm-empty">
    <strong>Not a Git repository</strong>
    <p>This workspace is not inside a repository.</p>
    <button type="button" onclick={initializeRepository} disabled={$gitStore.loading}>
      Initialize Repository
    </button>
  </div>
{:else}
  <section
    class="scm-panel"
    class:busy={$gitStore.loading}
    aria-label="Source Control"
    aria-busy={$gitStore.loading}
  >
    <header class="scm-header">
      <div>
        <button
          type="button"
          class="scm-repository-name"
          title={$gitStore.repository.repositoryRoot}
          onclick={() => changeBranch(false)}
        >
          {$gitStore.repository.repositoryRoot.split(/[\\/]/).at(-1)}
        </button>
        <button
          type="button"
          class="scm-branch-name"
          title="Switch branch"
          onclick={() => changeBranch(false)}
        >
          {$gitStore.repository.branch ?? "Detached HEAD"}
        </button>
      </div>
      <button
        type="button"
        title="Create branch"
        aria-label="Create branch"
        onclick={() => changeBranch(true)}
        disabled={$gitStore.loading}
      >
        ⑂+
      </button>
      <button
        type="button"
        title="Previous change since HEAD"
        aria-label="Previous change since HEAD"
        onclick={() => window.dispatchEvent(new Event("easy-mark-prev-change"))}
      >
        ↑
      </button>
      <button
        type="button"
        title="Next change since HEAD"
        aria-label="Next change since HEAD"
        onclick={() => window.dispatchEvent(new Event("easy-mark-next-change"))}
      >
        ↓
      </button>
      <button
        type="button"
        title="Refresh Git status"
        aria-label="Refresh Git status"
        onclick={() => gitStore.refresh()}
        disabled={$gitStore.loading}
      >
        {$gitStore.loading ? "…" : "↻"}
      </button>
    </header>

    <div class="scm-commit">
      <textarea
        bind:value={commitMessage}
        rows="3"
        placeholder="Commit message"
        aria-label="Commit message"
        onkeydown={(event) => {
          if ((event.ctrlKey || event.metaKey) && event.key === "Enter") void commit();
        }}
      ></textarea>
      <div class="scm-commit-actions">
        <button
          type="button"
          class="primary-button"
          onclick={() => commit()}
          disabled={!commitMessage.trim() || (!amend && stagedCount === 0) || $gitStore.loading}
          title="Commit staged changes (Ctrl+Enter)"
        >
          Commit {stagedCount > 0 ? `(${stagedCount})` : ""}
        </button>
        <button
          type="button"
          onclick={() => commit(true)}
          disabled={!commitMessage.trim() || (!amend && stagedCount === 0) || $gitStore.loading}
          title="Commit staged changes, then push"
        >Commit &amp; Push</button>
      </div>
      <label class="scm-amend">
        <input type="checkbox" bind:checked={amend} />
        Amend current commit
      </label>
      <div class="scm-index-actions">
        <button
          type="button"
          onclick={() => gitStore.stage([])}
          disabled={unstagedCount === 0 || $gitStore.loading}
        >
          Stage All
        </button>
        <button
          type="button"
          onclick={() => gitStore.unstage([])}
          disabled={stagedCount === 0 || $gitStore.loading}
        >
          Unstage All
        </button>
      </div>
      <div class="scm-remote-actions" aria-label="Remote Git actions">
        <button type="button" onclick={() => gitStore.fetch()} disabled={$gitStore.loading}>
          Fetch
        </button>
        <button type="button" onclick={() => gitStore.pull()} disabled={$gitStore.loading}>
          Pull
        </button>
        <button type="button" onclick={() => gitStore.push()} disabled={$gitStore.loading}>
          Push
        </button>
      </div>
    </div>

    {#if $gitStore.error}
      <p class="scm-message error" role="alert">{$gitStore.error}</p>
    {:else if $gitStore.lastOperation}
      <p class="scm-message" role="status">{$gitStore.lastOperation}</p>
    {/if}

    <div class="scm-groups">
      {#each groups as group}
        {#if group.files.length > 0}
          <section class="scm-group" aria-label={group.label}>
            <header>
              <button
                type="button"
                class="scm-group-toggle"
                aria-expanded={!collapsed.has(group.id)}
                onclick={() => toggleGroup(group.id)}
              >
                <span aria-hidden="true">{collapsed.has(group.id) ? "›" : "⌄"}</span>
                <strong>{group.label}</strong>
                <span>{group.files.length}</span>
              </button>
              {#if group.id === "staged"}
                <button
                  type="button"
                  title={`Unstage all ${group.label.toLowerCase()}`}
                  aria-label={`Unstage all ${group.label.toLowerCase()}`}
                  onclick={() => gitStore.unstage(group.files.map((file) => file.relativePath))}
                >
                  −
                </button>
              {:else}
                <button
                  type="button"
                  title={`Stage all ${group.label.toLowerCase()}`}
                  aria-label={`Stage all ${group.label.toLowerCase()}`}
                  onclick={() => gitStore.stage(group.files.map((file) => file.relativePath))}
                >
                  +
                </button>
              {/if}
            </header>
            {#if !collapsed.has(group.id)}
              <ul>
                {#each group.files as file (`${group.id}:${file.relativePath}`)}
                  <li class:selected={$gitStore.selectedPath === file.relativePath}>
                    <button
                      type="button"
                      class="scm-file"
                      title={`Open diff for ${file.relativePath}`}
                      aria-label={`${file.relativePath}, ${
                        group.id === "staged" ? file.indexStatus : file.worktreeStatus
                      }`}
                      onclick={() =>
                        gitStore.showDiff(
                          file,
                          group.id === "staged" ? "head-index" : "index-worktree",
                        )}
                      oncontextmenu={(event) => showMenu(event, file, group.id)}
                    >
                      <span class="scm-file-name">
                        {file.relativePath.split("/").at(-1)}
                        {#if file.originalRelativePath}
                          <small>← {file.originalRelativePath}</small>
                        {/if}
                      </span>
                      <span class="scm-file-path">
                        {file.relativePath.includes("/")
                          ? file.relativePath.slice(0, file.relativePath.lastIndexOf("/"))
                          : ""}
                      </span>
                      <span
                        class={`scm-status scm-status-${
                          group.id === "staged" ? file.indexStatus : file.worktreeStatus
                        }`}
                        aria-hidden="true"
                      >
                        {statusLabels[
                          group.id === "staged" ? file.indexStatus : file.worktreeStatus
                        ]}
                      </span>
                    </button>
                    <button
                      type="button"
                      class="scm-inline-action"
                      title={group.id === "staged" ? "Unstage file" : "Stage file"}
                      aria-label={`${group.id === "staged" ? "Unstage" : "Stage"} ${file.relativePath}`}
                      onclick={() =>
                        group.id === "staged"
                          ? gitStore.unstage([file.relativePath])
                          : gitStore.stage([file.relativePath])}
                    >
                      {group.id === "staged" ? "−" : "+"}
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          </section>
        {/if}
      {/each}

      {#if groups.every((group) => group.files.length === 0)}
        <p class="panel-empty">No changes in this workspace.</p>
      {/if}
    </div>

    {#if $gitStore.diffLoading}
      <p class="scm-message" role="status">Loading comparison…</p>
    {/if}
  </section>

  {#if menu}
    <div
      class="explorer-context-menu scm-context-menu"
      role="menu"
      tabindex="-1"
      style={`left:${menu.x}px;top:${menu.y}px`}
      onmouseleave={() => (menu = null)}
    >
      <button type="button" onclick={() => gitStore.showDiff(menu!.file, "head-worktree")}>
        Compare HEAD ↔ Working
      </button>
      <button type="button" onclick={() => gitStore.showDiff(menu!.file, "head-index")}>
        Compare HEAD ↔ Index
      </button>
      <button type="button" onclick={() => gitStore.showDiff(menu!.file, "index-worktree")}>
        Compare Index ↔ Working
      </button>
      <button
        type="button"
        disabled={menu.file.worktreeStatus === "deleted"}
        onclick={() => openFile(menu!.file)}
      >
        Open File
      </button>
      <button type="button" onclick={() => reveal(menu!.file)}>Reveal in Explorer</button>
      {#if menu.group === "staged"}
        <button type="button" onclick={() => gitStore.unstage([menu!.file.relativePath])}>
          Unstage
        </button>
      {:else}
        <button type="button" onclick={() => gitStore.stage([menu!.file.relativePath])}>Stage</button>
      {/if}
      {#if !["untracked", "ignored", "unmodified"].includes(menu.file.worktreeStatus)}
        <button class="danger" type="button" onclick={() => discard(menu!.file)}>
          {menu.file.worktreeStatus === "deleted" ? "Restore Deleted File…" : "Discard Changes…"}
        </button>
      {/if}
      <button type="button" onclick={() => copyPath(menu!.file)}>Copy Relative Path</button>
    </div>
  {/if}
{/if}
