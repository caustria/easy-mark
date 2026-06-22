<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { defaultHighlightStyle, syntaxHighlighting } from "@codemirror/language";
  import { EditorState } from "@codemirror/state";
  import {
    EditorView,
    highlightSpecialChars,
    keymap,
    lineNumbers,
  } from "@codemirror/view";
  import {
    goToNextChunk,
    goToPreviousChunk,
    MergeView,
    unifiedMergeView,
  } from "@codemirror/merge";
  import { appTheme, languageFor } from "./editorSetup";
  import type { EditableDocumentFormat } from "$lib/types/document";
  import type { GitDiffSelection } from "$lib/types/git";

  export let selection: GitDiffSelection;
  export let workingText: string;
  export let format: EditableDocumentFormat;
  export let onClose: () => void;
  export let onMode: (mode: GitDiffSelection["mode"]) => void;

  let host: HTMLDivElement;
  let style: "side-by-side" | "unified" = "side-by-side";
  let mergeView: MergeView | null = null;
  let unifiedView: EditorView | null = null;

  function pair() {
    switch (selection.mode) {
      case "head-index":
        return {
          left: selection.versions.head ?? "",
          right: selection.versions.index ?? "",
          leftLabel: "HEAD",
          rightLabel: "Index",
        };
      case "index-worktree":
        return {
          left: selection.versions.index ?? "",
          right: workingText,
          leftLabel: "Index",
          rightLabel: "Working buffer",
        };
      case "head-worktree":
      default:
        return {
          left: selection.versions.head ?? "",
          right: workingText,
          leftLabel: "HEAD",
          rightLabel: "Working buffer",
        };
    }
  }

  function extensions() {
    return [
      lineNumbers(),
      highlightSpecialChars(),
      syntaxHighlighting(defaultHighlightStyle, { fallback: true }),
      languageFor(format),
      appTheme,
      EditorState.readOnly.of(true),
      EditorView.editable.of(false),
      keymap.of([
        { key: "F7", run: goToNextChunk },
        { key: "Shift-F7", run: goToPreviousChunk },
      ]),
    ];
  }

  function destroyView() {
    mergeView?.destroy();
    unifiedView?.destroy();
    mergeView = null;
    unifiedView = null;
    if (host) host.replaceChildren();
  }

  function render() {
    if (!host) return;
    destroyView();
    const comparison = pair();
    if (style === "side-by-side") {
      mergeView = new MergeView({
        parent: host,
        a: { doc: comparison.left, extensions: extensions() },
        b: { doc: comparison.right, extensions: extensions() },
        highlightChanges: true,
        gutter: true,
        collapseUnchanged: { margin: 3, minSize: 8 },
        diffConfig: { scanLimit: 5000, timeout: 250 },
      });
    } else {
      unifiedView = new EditorView({
        parent: host,
        state: EditorState.create({
          doc: comparison.right,
          extensions: [
            ...extensions(),
            unifiedMergeView({
              original: comparison.left,
              gutter: true,
              highlightChanges: true,
              allowInlineDiffs: true,
              mergeControls: false,
              collapseUnchanged: { margin: 3, minSize: 8 },
              diffConfig: { scanLimit: 5000, timeout: 250 },
            }),
          ],
        }),
      });
    }
  }

  function navigate(next: boolean) {
    const view = unifiedView ?? mergeView?.b;
    if (view) (next ? goToNextChunk : goToPreviousChunk)(view);
  }

  onMount(render);
  onDestroy(destroyView);

  $: if (host) {
    selection;
    workingText;
    style;
    format;
    render();
  }
  $: comparison = pair();
</script>

<section class="git-diff-host" aria-label={`Git diff for ${selection.file.relativePath}`}>
  <header class="git-diff-toolbar">
    <strong>{selection.file.relativePath}</strong>
    <div class="git-diff-mode" aria-label="Git comparison">
      <button
        type="button"
        class:active={selection.mode === "head-worktree"}
        onclick={() => onMode("head-worktree")}
      >HEAD ↔ Working</button>
      <button
        type="button"
        class:active={selection.mode === "head-index"}
        onclick={() => onMode("head-index")}
      >HEAD ↔ Index</button>
      <button
        type="button"
        class:active={selection.mode === "index-worktree"}
        onclick={() => onMode("index-worktree")}
      >Index ↔ Working</button>
    </div>
    <button type="button" onclick={() => navigate(false)} title="Previous hunk (Shift+F7)">↑</button>
    <button type="button" onclick={() => navigate(true)} title="Next hunk (F7)">↓</button>
    <button
      type="button"
      class:active={style === "side-by-side"}
      onclick={() => (style = "side-by-side")}
    >Side by side</button>
    <button
      type="button"
      class:active={style === "unified"}
      onclick={() => (style = "unified")}
    >Unified</button>
    <button type="button" onclick={onClose}>Close</button>
  </header>
  <div class="git-diff-labels">
    <span>{comparison.leftLabel}</span>
    <span>{comparison.rightLabel}</span>
  </div>
  <div class="git-diff-editor" bind:this={host}></div>
</section>
