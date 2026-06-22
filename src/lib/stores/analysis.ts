import { get, writable } from "svelte/store";
import { documentsStore } from "./documents";
import {
  maxPreviewSourceCharacters,
  parseHtmlHeadings,
  parseMarkdown,
} from "$lib/services/documentAnalysis";
import type { DocumentAnalysis } from "$lib/types/analysis";

const initial: DocumentAnalysis = {
  documentId: null,
  format: null,
  html: "",
  headings: [],
  loading: false,
  error: "",
};

function createAnalysisStore() {
  const store = writable<DocumentAnalysis>(initial);
  let timer: ReturnType<typeof setTimeout> | null = null;
  let generation = 0;
  // Only re-parse when the active document's identity or content changes.
  // Scroll/selection updates flow through `setViewState`, which emits a new
  // documents-store value on every editor scroll tick; without this guard each
  // scroll re-parsed the document and reloaded the preview (and its assets).
  let lastSignature = "";

  documentsStore.subscribe((state) => {
    const active = state.open.find((document) => document.id === state.activeDocumentId);
    if (!active) {
      lastSignature = "";
      if (timer) clearTimeout(timer);
      store.set(initial);
      return;
    }
    const signature = `${active.id}:${active.format}:${active.changeVersion}:${active.diskRevision}`;
    if (signature === lastSignature) return;
    lastSignature = signature;
    generation += 1;
    const currentGeneration = generation;
    if (timer) clearTimeout(timer);
    store.set({
      ...get(store),
      documentId: active.id,
      format: active.format,
      loading: true,
      error: "",
    });
    timer = setTimeout(() => {
      if (currentGeneration !== generation) return;
      try {
        if (active.text.length > maxPreviewSourceCharacters) {
          store.set({
            documentId: active.id,
            format: active.format,
            html: "",
            headings: [],
            loading: false,
            error: "Preview disabled because this document exceeds the 4 MiB rendering limit.",
          });
          return;
        }
        if (active.format === "markdown" || active.format === "mdx") {
          const parsed = parseMarkdown(active.text);
          store.set({
            documentId: active.id,
            format: active.format,
            html: parsed.html,
            headings: parsed.headings,
            loading: false,
            error: "",
          });
        } else if (active.format === "html") {
          store.set({
            documentId: active.id,
            format: active.format,
            html: "",
            headings: parseHtmlHeadings(active.text),
            loading: false,
            error: "",
          });
        } else {
          store.set({
            documentId: active.id,
            format: active.format,
            html: "",
            headings: [],
            loading: false,
            error: "",
          });
        }
      } catch (cause) {
        store.set({
          documentId: active.id,
          format: active.format,
          html: "",
          headings: [],
          loading: false,
          error: cause instanceof Error ? cause.message : String(cause),
        });
      }
    }, active.degradedMode ? 300 : 150);
  });
  return { subscribe: store.subscribe };
}

export const analysisStore = createAnalysisStore();

type NavigationRequest = { offset: number; slug: string; nonce: number } | null;
export const documentNavigation = writable<NavigationRequest>(null);
export const editorCursorOffset = writable(0);

export function navigateToHeading(offset: number, slug: string) {
  documentNavigation.set({ offset, slug, nonce: Date.now() });
}
