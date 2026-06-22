<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { EditorState, type Extension } from "@codemirror/state";
  import { EditorView } from "@codemirror/view";
  import { openSearchPanel } from "@codemirror/search";
  import type { EditorDocument } from "$lib/stores/documents";
  import { documentService } from "$lib/services/document";
  import { LineDiffWorker } from "$lib/services/lineDiff";
  import { isRemoteAsset, resolveWorkspaceRelative } from "$lib/services/previewPaths";
  import type { LineChangeHunk } from "$lib/types/diff";
  import type { AppSettings } from "$lib/types/settings";
  import type { PersistedEditorState } from "$lib/types/workspace";
  import { createChangeGutter } from "./changeGutter";
  import { buildExtensions } from "./editorSetup";
  import { createLivePreview } from "./livePreview";

  export let document: EditorDocument;
  export let settings: AppSettings;
  export let openIds: string[] = [];
  export let livePreview = false;
  export let onChange: (id: string, text: string) => void;
  export let onCursor: (offset: number) => void = () => {};
  export let onScrollRatio: (ratio: number) => void = () => {};
  export let baselineText: string | undefined = undefined;
  export let baselineRevision = "";
  export let onHunk: (hunk: LineChangeHunk | null) => void = () => {};
  export let onViewState: (
    id: string,
    state: Omit<PersistedEditorState, "relativePath">,
  ) => void = () => {};

  // Resolve a Markdown image target for the inline live-preview widget using the
  // same root-validating loaders the preview pane uses. Remote and anchor
  // targets are not loaded into the application shell.
  async function resolveLivePreviewImage(
    doc: EditorDocument,
    target: string,
  ): Promise<string | null> {
    if (!target || target.startsWith("#") || isRemoteAsset(target)) return null;
    const resolved = resolveWorkspaceRelative(doc.relativePath, target);
    try {
      if (resolved && resolved.relativePath !== doc.relativePath) {
        return await documentService.readAsset(doc.rootId, resolved.relativePath);
      }
      return await documentService.readPreviewImage(doc.rootId, doc.relativePath, target);
    } catch {
      return null;
    }
  }

  // In live preview the editor should read like the rendered preview, so its
  // content uses the preview's proportional font/spacing instead of the
  // monospace editor font. Inline/fenced code keep monospace via `.cm-em-code`.
  const livePreviewTheme = EditorView.theme({
    ".cm-content": {
      fontFamily: "Inter, system-ui, sans-serif",
      fontSize: "var(--em-editor-font-size)",
      lineHeight: "1.7",
      minWidth: "0",
    },
  });

  function extrasFor(doc: EditorDocument): Extension[] {
    const extras: Extension[] = [changeGutter.extension];
    if (
      livePreview &&
      !doc.degradedMode &&
      (doc.format === "markdown" || doc.format === "mdx")
    ) {
      extras.push(
        createLivePreview({ resolveImage: (target) => resolveLivePreviewImage(doc, target) }),
        livePreviewTheme,
      );
    }
    return extras;
  }

  let host: HTMLDivElement;
  let view: EditorView | null = null;
  let diffTimer: ReturnType<typeof setTimeout> | null = null;
  let diffSequence = 0;
  let viewStateTimer: ReturnType<typeof setTimeout> | null = null;
  let suppressScrollSync = false;
  const diffWorker = new LineDiffWorker();
  const changeGutter = createChangeGutter((hunk) => onHunk(hunk));

  // Per-document editor state so cursor, selection, fold, undo history, and
  // scroll position survive switching between tabs without re-reading disk.
  const cache = new Map<string, { state: EditorState; scrollTop: number; scrollLeft: number }>();

  let mountedId: string | null = null;
  let mountedRevision: string | null = null;
  let mountedComparisonKey = "";
  let mountedSettingsKey = "";

  function flushViewState() {
    if (!view || !mountedId) return;
    onViewState(mountedId, {
      selectionAnchor: view.state.selection.main.anchor,
      selectionHead: view.state.selection.main.head,
      scrollTop: Math.max(0, Math.round(view.scrollDOM.scrollTop)),
      scrollLeft: Math.max(0, Math.round(view.scrollDOM.scrollLeft)),
    });
  }

  function stateFor(doc: EditorDocument): EditorState {
    const anchor = Math.min(doc.viewState.selectionAnchor, doc.text.length);
    const head = Math.min(doc.viewState.selectionHead, doc.text.length);
    return EditorState.create({
      doc: doc.text,
      selection: { anchor, head },
      extensions: buildExtensions(doc.format, doc.editorConfig, settings, doc.degradedMode, {
        onChange: (text) => {
          onChange(doc.id, text);
          scheduleDiff(text);
        },
        onCursor: (offset) => {
          onCursor(offset);
          scheduleViewState();
        },
      }, extrasFor(doc)),
    });
  }

  function scheduleViewState() {
    if (viewStateTimer) clearTimeout(viewStateTimer);
    viewStateTimer = setTimeout(() => {
      viewStateTimer = null;
      flushViewState();
    }, 100);
  }

  function handleScroll() {
    scheduleViewState();
    if (!suppressScrollSync) onScrollRatio(scrollRatio());
  }

  function scheduleDiff(currentText?: string, immediate = false) {
    if (diffTimer) clearTimeout(diffTimer);
    const sequence = ++diffSequence;
    const baseline = baselineText;
    if (!view || baseline === undefined) {
      if (view) changeGutter.setHunks(view, []);
      onHunk(null);
      return;
    }
    const current = currentText ?? view.state.doc.toString();
    diffTimer = setTimeout(
      () => {
        void diffWorker
          .compare(baseline, current)
          .then((hunks) => {
            if (sequence !== diffSequence || !view) return;
            changeGutter.setHunks(view, hunks);
          })
          .catch(() => {
            if (sequence === diffSequence && view) changeGutter.setHunks(view, []);
          });
      },
      immediate ? 0 : document.degradedMode ? 300 : 120,
    );
  }

  function stash() {
    if (view && mountedId) {
      cache.set(mountedId, {
        state: view.state,
        scrollTop: view.scrollDOM.scrollTop,
        scrollLeft: view.scrollDOM.scrollLeft,
      });
      scheduleViewState();
    }
  }

  function show(doc: EditorDocument) {
    if (!view) return;
    stash();
    const cached = cache.get(doc.id);
    view.setState(cached?.state ?? stateFor(doc));
    mountedId = doc.id;
    mountedRevision = doc.diskRevision;
    const scrollTop = cached?.scrollTop ?? doc.viewState.scrollTop;
    const scrollLeft = cached?.scrollLeft ?? doc.viewState.scrollLeft;
    requestAnimationFrame(() => {
      if (view) {
        view.scrollDOM.scrollTop = scrollTop;
        view.scrollDOM.scrollLeft = scrollLeft;
        if (doc.viewState.selectionHead > 0 || scrollTop > 0) {
          view.dispatch({
            effects: EditorView.scrollIntoView(view.state.selection.main.head, { y: "center" }),
          });
        }
      }
    });
    scheduleDiff(doc.text, true);
  }

  function reconcile(doc: EditorDocument) {
    // The shown document changed on disk (a save or external reload). Replace
    // the buffer only when it genuinely diverges from the editor, while
    // explicitly preserving the user's selection and scroll position.
    if (!view) return;
    if (view.state.doc.toString() === doc.text) return;
    const selection = view.state.selection;
    const scrollTop = view.scrollDOM.scrollTop;
    const scrollLeft = view.scrollDOM.scrollLeft;
    const maxPosition = doc.text.length;
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: doc.text },
      selection: {
        anchor: Math.min(selection.main.anchor, maxPosition),
        head: Math.min(selection.main.head, maxPosition),
      },
    });
    requestAnimationFrame(() => {
      if (!view) return;
      view.scrollDOM.scrollTop = scrollTop;
      view.scrollDOM.scrollLeft = scrollLeft;
    });
    cache.delete(doc.id);
    scheduleDiff(doc.text, true);
  }

  export function focusEditor() {
    view?.focus();
  }

  export function openFind() {
    if (view) {
      openSearchPanel(view);
      requestAnimationFrame(() => {
        view?.dom.querySelector<HTMLInputElement>(".cm-search input[name=search]")?.focus();
      });
    }
  }

  export function scrollToRatio(ratio: number) {
    if (!view) return;
    const maximum = Math.max(0, view.scrollDOM.scrollHeight - view.scrollDOM.clientHeight);
    const target = maximum * Math.max(0, Math.min(1, ratio));
    if (Math.abs(view.scrollDOM.scrollTop - target) < 1) return;
    suppressScrollSync = true;
    view.scrollDOM.scrollTop = target;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => (suppressScrollSync = false)),
    );
  }

  export function scrollRatio() {
    if (!view) return 0;
    const maximum = Math.max(1, view.scrollDOM.scrollHeight - view.scrollDOM.clientHeight);
    return view.scrollDOM.scrollTop / maximum;
  }

  export function revealOffset(offset: number) {
    if (!view) return;
    const position = Math.max(0, Math.min(offset, view.state.doc.length));
    view.dispatch({
      selection: { anchor: position },
      effects: EditorView.scrollIntoView(position, { y: "center" }),
    });
    view.focus();
  }

  export function nextChange() {
    if (view) changeGutter.next(view);
  }

  export function previousChange() {
    if (view) changeGutter.previous(view);
  }

  onMount(() => {
    view = new EditorView({ parent: host });
    view.scrollDOM.addEventListener("scroll", handleScroll, { passive: true });
    window.addEventListener("easy-mark-flush-editor-state", flushViewState);
    show(document);
  });

  onDestroy(() => {
    if (diffTimer) clearTimeout(diffTimer);
    if (viewStateTimer) clearTimeout(viewStateTimer);
    flushViewState();
    window.removeEventListener("easy-mark-flush-editor-state", flushViewState);
    diffWorker.destroy();
    view?.destroy();
    view = null;
  });

  $: if (view && document.id !== mountedId) {
    show(document);
  } else if (view && document.id === mountedId && document.diskRevision !== mountedRevision) {
    mountedRevision = document.diskRevision;
    reconcile(document);
  }

  $: comparisonKey = `${document.id}:${baselineRevision}:${baselineText === undefined ? "off" : "on"}`;
  $: if (view && comparisonKey !== mountedComparisonKey) {
    mountedComparisonKey = comparisonKey;
    scheduleDiff(undefined, true);
  }

  $: settingsKey = `${settings.editorTabSize}:${settings.editorWordWrap}:${settings.editorFontSize}:${settings.editorFontFamily}:${livePreview}`;
  $: if (view && settingsKey !== mountedSettingsKey) {
    const initialSettings = mountedSettingsKey === "";
    mountedSettingsKey = settingsKey;
    const text = view.state.doc.toString();
    const selection = view.state.selection;
    const scrollTop = view.scrollDOM.scrollTop;
    const scrollLeft = view.scrollDOM.scrollLeft;
    view.setState(stateFor({ ...document, text }));
    view.dispatch({ selection });
    requestAnimationFrame(() => {
      if (!view) return;
      view.scrollDOM.scrollTop = initialSettings ? document.viewState.scrollTop : scrollTop;
      view.scrollDOM.scrollLeft = initialSettings ? document.viewState.scrollLeft : scrollLeft;
      if (initialSettings && (document.viewState.selectionHead > 0 || document.viewState.scrollTop > 0)) {
        view.dispatch({
          effects: EditorView.scrollIntoView(view.state.selection.main.head, { y: "center" }),
        });
      }
    });
  }

  // Drop cached state for documents that are no longer open so a reopened path
  // starts from its freshly loaded content.
  $: {
    for (const id of [...cache.keys()]) {
      if (!openIds.includes(id)) cache.delete(id);
    }
  }
</script>

<div class="code-editor" bind:this={host}></div>
