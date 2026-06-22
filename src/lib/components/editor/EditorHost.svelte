<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { documentsStore } from "$lib/stores/documents";
  import { gitService } from "$lib/services/git";
  import { gitStore } from "$lib/stores/git";
  import { workspaceStore } from "$lib/stores/workspace";
  import { documentNavigation, editorCursorOffset } from "$lib/stores/analysis";
  import type { LineChangeHunk } from "$lib/types/diff";
  import type { Workspace } from "$lib/types/workspace";
  import PreviewHost from "$lib/components/preview/PreviewHost.svelte";
  import CodeMirror from "./CodeMirror.svelte";
  import EditorTabs from "./EditorTabs.svelte";
  import GitDiffHost from "./GitDiffHost.svelte";
  import SplitDivider from "./SplitDivider.svelte";

  export let workspace: Workspace;

  $: state = $documentsStore;
  $: active = state.open.find((document) => document.id === state.activeDocumentId) ?? null;
  $: openIds = state.open.map((document) => document.id);

  function closeDocument(id: string) {
    const document = state.open.find((entry) => entry.id === id);
    if (
      document?.dirty &&
      !window.confirm(`Discard unsaved changes to “${document.relativePath}”?`)
    ) {
      return;
    }
    documentsStore.close(id);
  }

  function closeAll() {
    const dirty = state.open.some((document) => document.dirty);
    if (dirty && !window.confirm("Discard unsaved changes to all open documents?")) return;
    documentsStore.closeAll();
  }

  function closeOthers(id: string) {
    const dirty = state.open.some((document) => document.id !== id && document.dirty);
    if (dirty && !window.confirm("Discard unsaved changes to the other open documents?")) return;
    documentsStore.closeOthers(id);
  }

  let autosaveTimer: ReturnType<typeof setTimeout> | null = null;
  let autosaveSignature = "";
  let editor: CodeMirror | null = null;
  let preview: PreviewHost | null = null;
  let findOverlayVisible = false;
  let splitRatio = 50;
  // While the divider is being dragged this holds the live ratio and takes
  // precedence over the persisted setting, so the reactive below cannot reset
  // the divider mid-drag (the snap-back fixed in §25 Phase 27). Cleared on commit.
  let dragRatio: number | null = null;
  let previousViewKey = "";
  let scrollSyncSource: "editor" | "preview" | null = null;
  let scrollSyncReleaseTimer: ReturnType<typeof setTimeout> | null = null;
  const scrollRatios = new Map<string, number>();
  let headText: string | undefined = undefined;
  let headRevision = "";
  let inspectedHunk: LineChangeHunk | null = null;
  let comparisonSequence = 0;

  function diffFormat(path: string) {
    const extension = path.split(".").at(-1)?.toLowerCase();
    if (extension === "md" || extension === "markdown") return "markdown" as const;
    if (extension === "mdx") return "mdx" as const;
    if (extension === "html" || extension === "htm") return "html" as const;
    return "text" as const;
  }

  $: {
    const signature = state.open
      .filter((document) => document.dirty)
      .map((document) => `${document.id}:${document.changeVersion}`)
      .join("|");
    if (
      $workspaceStore.settings.autosave === "after-delay" &&
      signature &&
      signature !== autosaveSignature
    ) {
      autosaveSignature = signature;
      if (autosaveTimer) clearTimeout(autosaveTimer);
      autosaveTimer = setTimeout(
        () => void documentsStore.saveAll().catch(() => {}),
        Math.max(250, $workspaceStore.settings.autosaveDelayMs),
      );
    } else if (!signature) {
      autosaveSignature = "";
      if (autosaveTimer) clearTimeout(autosaveTimer);
      autosaveTimer = null;
    }
  }

  onDestroy(() => {
    if (autosaveTimer) clearTimeout(autosaveTimer);
    if (scrollSyncReleaseTimer) clearTimeout(scrollSyncReleaseTimer);
  });
  onMount(() => {
    const find = async () => {
      if (!active) return;
      if (effectiveMode === "preview-only") {
        findOverlayVisible = true;
        await tick();
      }
      editor?.openFind();
    };
    // Git change-navigation now lives in the Source Control panel and reaches
    // the active editor through these window events (§25 Phase 19).
    const nextChange = () => editor?.nextChange();
    const previousChange = () => editor?.previousChange();
    const captureViewPosition = () => {
      if (!active) return;
      const ratio =
        effectiveMode === "preview-only"
          ? preview?.scrollRatio()
          : effectiveMode === "split"
            ? Math.max(editor?.scrollRatio() ?? 0, preview?.scrollRatio() ?? 0)
            : editor?.scrollRatio();
      if (ratio !== undefined) scrollRatios.set(active.id, ratio);
    };
    window.addEventListener("easy-mark-find", find);
    window.addEventListener("easy-mark-before-view-change", captureViewPosition);
    window.addEventListener("easy-mark-next-change", nextChange);
    window.addEventListener("easy-mark-prev-change", previousChange);
    return () => {
      window.removeEventListener("easy-mark-find", find);
      window.removeEventListener("easy-mark-before-view-change", captureViewPosition);
      window.removeEventListener("easy-mark-next-change", nextChange);
      window.removeEventListener("easy-mark-prev-change", previousChange);
    };
  });

  async function loadHeadComparison() {
    const document = active;
    const repository = $gitStore.repository;
    const sequence = ++comparisonSequence;
    inspectedHunk = null;
    if (!document || !repository) {
      headText = undefined;
      headRevision = `${sequence}:none`;
      return;
    }
    const status = repository.files.find((file) => file.relativePath === document.relativePath);
    try {
      const versions = await gitService.fileVersions(
        document.rootId,
        document.relativePath,
        status?.originalRelativePath,
      );
      if (sequence !== comparisonSequence) return;
      // A file absent from HEAD is treated as entirely added.
      headText = versions.head ?? "";
      headRevision = `${repository.head ?? "unborn"}:${document.relativePath}:${sequence}`;
    } catch {
      if (sequence !== comparisonSequence) return;
      headText = undefined;
      headRevision = `${sequence}:error`;
    }
  }

  $: comparisonSource = `${active?.id ?? ""}:${active?.relativePath ?? ""}:${
    $gitStore.repository?.head ?? ""
  }:${$gitStore.lastOperation}`;
  $: if (comparisonSource) {
    void loadHeadComparison();
  }

  $: if ($documentNavigation && editor) {
    editor.revealOffset($documentNavigation.offset);
  }

  // Markdown/MDX default to the in-editor live preview (§25). HTML cannot render
  // inline, so a "live" preference falls back to the split source+iframe view.
  $: previewMode = $workspaceStore.settings.previewMode;
  $: isMarkdownDoc = !!active && (active.format === "markdown" || active.format === "mdx");
  $: effectiveMode = previewMode === "live" && !isMarkdownDoc ? "split" : previewMode;
  $: livePreviewActive = effectiveMode === "live";
  $: splitRatio = dragRatio ?? $workspaceStore.settings.splitRatio;
  $: viewKey = `${active?.id ?? ""}:${effectiveMode}`;
  $: if (active && viewKey !== previousViewKey) {
    previousViewKey = viewKey;
    if (effectiveMode !== "preview-only") findOverlayVisible = false;
    const ratio =
      scrollRatios.get(active.id) ??
      (active.viewState.scrollTop > 0 ? editor?.scrollRatio() : undefined) ??
      0;
    void tick().then(() =>
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          editor?.scrollToRatio(ratio);
          preview?.scrollToRatio(ratio);
        }),
      ),
    );
  }

  function syncFromEditor(ratio: number) {
    if (!active) return;
    if (scrollSyncSource === "preview") return;
    scrollRatios.set(active.id, ratio);
    scrollSyncSource = "editor";
    preview?.scrollToRatio(ratio);
    releaseScrollSync("editor");
  }

  function syncFromPreview(ratio: number) {
    if (!active) return;
    if (scrollSyncSource === "editor") return;
    scrollRatios.set(active.id, ratio);
    scrollSyncSource = "preview";
    editor?.scrollToRatio(ratio);
    releaseScrollSync("preview");
  }

  function releaseScrollSync(source: "editor" | "preview") {
    if (scrollSyncReleaseTimer) clearTimeout(scrollSyncReleaseTimer);
    // Keep the source lock through delayed browser scroll events. Every new
    // user-originated event extends it, while callbacks echoed by the target
    // pane are ignored instead of being reflected back.
    scrollSyncReleaseTimer = setTimeout(() => {
      if (scrollSyncSource === source) scrollSyncSource = null;
      scrollSyncReleaseTimer = null;
    }, 80);
  }

  function persistSplitRatio(ratio: number) {
    void workspaceStore.updateSettings({ ...$workspaceStore.settings, splitRatio: ratio });
  }

  function reloadConflict() {
    if (!active) return;
    if (active.dirty && !window.confirm("Discard local edits and reload the disk version?")) return;
    void documentsStore.reload(active.id);
  }

  function saveConflictAs() {
    if (!active) return;
    const relativePath = window.prompt("Save a copy as a workspace-relative path", active.relativePath);
    if (relativePath && relativePath !== active.relativePath) {
      void documentsStore.saveAs(active.id, relativePath);
    }
  }
</script>

<div class="editor-host">
  {#if state.open.length > 0}
    <EditorTabs
      open={state.open}
      activeId={state.activeDocumentId}
      onActivate={(id) => documentsStore.activate(id)}
      onClose={closeDocument}
      onCloseOthers={closeOthers}
      onCloseAll={closeAll}
    />
  {/if}

  {#if active}
    {#if active.externallyModified}
      <div class="conflict-banner" role="alert">
        <span>{active.missingOnDisk ? "This file was deleted on disk." : "This file changed on disk."}</span>
        {#if !active.missingOnDisk}
          <button type="button" onclick={() => documentsStore.compareWithDisk(active.id)}>Compare</button>
          <button type="button" onclick={() => documentsStore.overwrite(active.id)}>Overwrite</button>
          <button type="button" onclick={reloadConflict}>Reload</button>
        {/if}
        <button type="button" onclick={saveConflictAs}>Save As…</button>
      </div>
    {/if}
    {#if $gitStore.diffSelection}
      <GitDiffHost
        selection={$gitStore.diffSelection}
        workingText={$documentsStore.open.find(
          (document) => document.relativePath === $gitStore.diffSelection?.file.relativePath,
        )?.text ?? $gitStore.diffSelection.versions.worktree ?? ""}
        format={$documentsStore.open.find(
          (document) => document.relativePath === $gitStore.diffSelection?.file.relativePath,
        )?.format ?? diffFormat($gitStore.diffSelection.file.relativePath)}
        onMode={(mode) => gitStore.setDiffMode(mode)}
        onClose={() => gitStore.clearDiff()}
      />
    {/if}
  {/if}

  {#if !$gitStore.diffSelection}
    <div
      class="editor-surface"
      class:split={effectiveMode === "split"}
      class:split-horizontal={$workspaceStore.settings.splitOrientation === "horizontal"}
      class:preview-only={effectiveMode === "preview-only"}
      class:source-only={effectiveMode === "live"}
      style={`--source-ratio:${splitRatio}%`}
    >
      {#if active}
        <div class:find-overlay={findOverlayVisible} class="source-pane">
          {#if findOverlayVisible}
            <button
              type="button"
              class="find-overlay-close"
              aria-label="Close document search overlay"
              onclick={() => (findOverlayVisible = false)}
            >Close</button>
          {/if}
          <CodeMirror
            bind:this={editor}
            document={active}
            settings={$workspaceStore.settings}
            {openIds}
            livePreview={livePreviewActive}
            baselineText={headText}
            baselineRevision={headRevision}
            onChange={(id, text) => documentsStore.setText(id, text)}
            onCursor={(offset) => editorCursorOffset.set(offset)}
            onScrollRatio={syncFromEditor}
            onViewState={(id, viewState) => documentsStore.setViewState(id, viewState)}
            onHunk={(hunk) => (inspectedHunk = hunk)}
          />
        </div>
        {#if effectiveMode === "split"}
          <SplitDivider
            orientation={$workspaceStore.settings.splitOrientation}
            value={splitRatio}
            onResize={(ratio) => (dragRatio = ratio)}
            onCommit={(ratio) => {
              persistSplitRatio(ratio);
              dragRatio = null;
            }}
          />
        {/if}
        <div class="preview-pane">
          <PreviewHost bind:this={preview} document={active} onScrollRatio={syncFromPreview} />
        </div>
      {:else}
        <section class="empty-editor" aria-labelledby="editor-empty-title">
          <p class="eyebrow">{workspace.name}</p>
          <h1 id="editor-empty-title">Select a document</h1>
          <p>Open a Markdown, HTML, or text file from the explorer to start editing.</p>
        </section>
      {/if}
    </div>
  {/if}

  {#if inspectedHunk && !$gitStore.diffSelection}
    <aside class="change-inspector" aria-label="Changed lines since HEAD">
      <header>
        <strong>{inspectedHunk.kind} since HEAD</strong>
        <span>
          HEAD {inspectedHunk.startLineA}–{inspectedHunk.endLineA};
          current {inspectedHunk.startLineB}–{inspectedHunk.endLineB}
        </span>
        <button type="button" onclick={() => (inspectedHunk = null)}>Close</button>
      </header>
      <div>
        <section>
          <h2>HEAD</h2>
          <pre>{inspectedHunk.originalText || "∅"}</pre>
        </section>
        <section>
          <h2>Working buffer</h2>
          <pre>{inspectedHunk.currentText || "∅"}</pre>
        </section>
      </div>
    </aside>
  {/if}

  {#if active?.conflictDiskText !== undefined}
    <div class="conflict-compare" role="dialog" aria-label="Compare local and disk content">
      <header>
        <strong>Local edits vs disk</strong>
        <button
          type="button"
          onclick={() => documentsStore.dismissConflictCompare(active!.id)}
        >Close</button>
      </header>
      <div>
        <section><h2>Local</h2><pre>{active.text}</pre></section>
        <section><h2>Disk</h2><pre>{active.conflictDiskText}</pre></section>
      </div>
    </div>
  {/if}

</div>
