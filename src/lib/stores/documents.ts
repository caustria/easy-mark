import { get, writable } from "svelte/store";
import { documentService, type DocumentService } from "$lib/services/document";
import type { OpenDocument } from "$lib/types/document";
import type { FilesystemEvent } from "$lib/types/filesystem";
import type { PersistedEditorState } from "$lib/types/workspace";

/**
 * An open document plus editor-only bookkeeping. `baselineText` is the text as
 * it exists on disk (after the last successful load or save); the document is
 * dirty whenever the live `text` diverges from it.
 */
export type EditorDocument = OpenDocument & {
  baselineText: string;
  changeVersion: number;
  missingOnDisk: boolean;
  conflictDiskText?: string;
  viewState: Omit<PersistedEditorState, "relativePath">;
};

type ClosedDocument = { rootId: string; relativePath: string };

export type DocumentsState = {
  open: EditorDocument[];
  activeDocumentId: string | null;
  loading: boolean;
  error: string;
  closedStack: ClosedDocument[];
};

const initialState: DocumentsState = {
  open: [],
  activeDocumentId: null,
  loading: false,
  error: "",
  closedStack: [],
};

const CLOSED_STACK_LIMIT = 20;

export function createDocumentsStore(service: DocumentService = documentService) {
  const { subscribe, set, update } = writable<DocumentsState>(initialState);

  function adopt(
    document: OpenDocument,
    viewState: Omit<PersistedEditorState, "relativePath"> = {
      selectionAnchor: 0,
      selectionHead: 0,
      scrollTop: 0,
      scrollLeft: 0,
    },
  ) {
    update((state) => {
      const entry: EditorDocument = {
        ...document,
        baselineText: document.text,
        changeVersion: 0,
        missingOnDisk: false,
        conflictDiskText: undefined,
        viewState,
      };
      return {
        ...state,
        open: [...state.open.filter((existing) => existing.id !== document.id), entry],
        activeDocumentId: document.id,
        loading: false,
        closedStack: state.closedStack.filter(
          (closed) =>
            !(closed.rootId === document.rootId && closed.relativePath === document.relativePath),
        ),
      };
    });
  }

  async function load(
    rootId: string,
    relativePath: string,
    reader: (rootId: string, relativePath: string) => Promise<OpenDocument>,
    viewState?: Omit<PersistedEditorState, "relativePath">,
  ) {
    const existing = get({ subscribe }).open.find(
      (document) => document.rootId === rootId && document.relativePath === relativePath,
    );
    if (existing) {
      update((state) => ({ ...state, activeDocumentId: existing.id, error: "" }));
      return;
    }
    update((state) => ({ ...state, loading: true, error: "" }));
    try {
      adopt(await reader(rootId, relativePath), viewState);
    } catch (cause) {
      update((state) => ({
        ...state,
        loading: false,
        error: cause instanceof Error ? cause.message : String(cause),
      }));
    }
  }

  function rememberClosed(document: EditorDocument, stack: ClosedDocument[]): ClosedDocument[] {
    const next = [
      { rootId: document.rootId, relativePath: document.relativePath },
      ...stack.filter(
        (closed) =>
          !(closed.rootId === document.rootId && closed.relativePath === document.relativePath),
      ),
    ];
    return next.slice(0, CLOSED_STACK_LIMIT);
  }

  function removeMany(predicate: (document: EditorDocument) => boolean) {
    update((state) => {
      const closing = state.open.filter(predicate);
      const open = state.open.filter((document) => !predicate(document));
      let closedStack = state.closedStack;
      for (const document of closing) {
        closedStack = rememberClosed(document, closedStack);
      }
      const stillActive = open.some((document) => document.id === state.activeDocumentId);
      return {
        ...state,
        open,
        closedStack,
        activeDocumentId: stillActive ? state.activeDocumentId : (open.at(-1)?.id ?? null),
      };
    });
  }

  return {
    subscribe,
    open(rootId: string, relativePath: string) {
      return load(rootId, relativePath, (root, path) => service.read(root, path));
    },
    openAsText(rootId: string, relativePath: string) {
      return load(rootId, relativePath, (root, path) => service.readAsText(root, path));
    },
    activate(documentId: string) {
      update((state) => ({ ...state, activeDocumentId: documentId }));
    },
    async restore(
      rootId: string,
      editors: PersistedEditorState[],
      activeRelativePath: string | null,
    ) {
      for (const editor of editors) {
        await load(
          rootId,
          editor.relativePath,
          (root, path) => service.read(root, path),
          {
            selectionAnchor: editor.selectionAnchor,
            selectionHead: editor.selectionHead,
            scrollTop: editor.scrollTop,
            scrollLeft: editor.scrollLeft,
          },
        );
      }
      const active = get({ subscribe }).open.find(
        (document) =>
          document.rootId === rootId && document.relativePath === activeRelativePath,
      );
      if (active) this.activate(active.id);
    },
    setViewState(
      documentId: string,
      viewState: Omit<PersistedEditorState, "relativePath">,
    ) {
      update((state) => ({
        ...state,
        open: state.open.map((document) =>
          document.id === documentId ? { ...document, viewState } : document,
        ),
      }));
    },
    setText(documentId: string, text: string) {
      update((state) => ({
        ...state,
        open: state.open.map((document) =>
          document.id === documentId
            ? {
                ...document,
                text,
                dirty: text !== document.baselineText,
                changeVersion: document.changeVersion + 1,
              }
            : document,
        ),
      }));
    },
    async save(documentId: string) {
      const document = get({ subscribe }).open.find((entry) => entry.id === documentId);
      if (!document || !document.dirty) return;
      try {
        const diskRevision = await service.write({
          rootId: document.rootId,
          relativePath: document.relativePath,
          text: document.text,
          lineEnding: document.editorConfig.endOfLine ?? document.lineEnding,
          encoding: document.encoding,
          hadBom: document.hadBom,
          insertFinalNewline: document.editorConfig.insertFinalNewline,
          expectedRevision: document.diskRevision,
        });
        update((state) => ({
          ...state,
          error: "",
          open: state.open.map((entry) =>
            entry.id === documentId
              ? {
                  ...entry,
                  baselineText: entry.text,
                  dirty: false,
                  externallyModified: false,
                  missingOnDisk: false,
                  conflictDiskText: undefined,
                  diskRevision,
                }
              : entry,
          ),
        }));
      } catch (cause) {
        const message = cause instanceof Error ? cause.message : String(cause);
        update((state) => ({ ...state, error: message }));
        throw new Error(message);
      }
    },
    async saveAll() {
      const dirty = get({ subscribe }).open.filter((document) => document.dirty);
      for (const document of dirty) {
        await this.save(document.id);
      }
    },
    close(documentId: string) {
      removeMany((document) => document.id === documentId);
    },
    closeOthers(documentId: string) {
      removeMany((document) => document.id !== documentId);
    },
    closeAll() {
      removeMany(() => true);
    },
    reopenClosed() {
      const { closedStack } = get({ subscribe });
      const [last, ...rest] = closedStack;
      if (!last) return;
      update((state) => ({ ...state, closedStack: rest }));
      void this.open(last.rootId, last.relativePath);
    },
    /** Re-read a document from disk, replacing the buffer when it is clean. */
    async reload(documentId: string) {
      const document = get({ subscribe }).open.find((entry) => entry.id === documentId);
      if (!document) return;
      try {
        const loaded = await service.read(document.rootId, document.relativePath);
        update((state) => ({
          ...state,
          error: "",
          open: state.open.map((entry) =>
            entry.id === documentId
              ? {
                  ...loaded,
                  baselineText: loaded.text,
                  changeVersion: entry.changeVersion,
                  missingOnDisk: false,
                  conflictDiskText: undefined,
                  viewState: entry.viewState,
                }
              : entry,
          ),
        }));
      } catch (cause) {
        update((state) => ({
          ...state,
          error: cause instanceof Error ? cause.message : String(cause),
        }));
      }
    },
    /** Flag an open document as changed on disk (used by the filesystem watcher). */
    markExternallyModified(documentId: string) {
      update((state) => ({
        ...state,
        open: state.open.map((document) =>
          document.id === documentId ? { ...document, externallyModified: true } : document,
        ),
      }));
    },
    async compareWithDisk(documentId: string) {
      const document = get({ subscribe }).open.find((entry) => entry.id === documentId);
      if (!document) return;
      try {
        const disk = await service.read(document.rootId, document.relativePath);
        update((state) => ({
          ...state,
          open: state.open.map((entry) =>
            entry.id === documentId ? { ...entry, conflictDiskText: disk.text } : entry,
          ),
        }));
      } catch (cause) {
        update((state) => ({
          ...state,
          error: cause instanceof Error ? cause.message : String(cause),
        }));
      }
    },
    dismissConflictCompare(documentId: string) {
      update((state) => ({
        ...state,
        open: state.open.map((entry) =>
          entry.id === documentId ? { ...entry, conflictDiskText: undefined } : entry,
        ),
      }));
    },
    async overwrite(documentId: string) {
      const document = get({ subscribe }).open.find((entry) => entry.id === documentId);
      if (!document) return;
      try {
        const diskRevision = await service.write({
          rootId: document.rootId,
          relativePath: document.relativePath,
          text: document.text,
          lineEnding: document.editorConfig.endOfLine ?? document.lineEnding,
          encoding: document.encoding,
          hadBom: document.hadBom,
          insertFinalNewline: document.editorConfig.insertFinalNewline,
        });
        update((state) => ({
          ...state,
          error: "",
          open: state.open.map((entry) =>
            entry.id === documentId
              ? {
                  ...entry,
                  baselineText: entry.text,
                  dirty: false,
                  externallyModified: false,
                  missingOnDisk: false,
                  conflictDiskText: undefined,
                  diskRevision,
                }
              : entry,
          ),
        }));
      } catch (cause) {
        update((state) => ({
          ...state,
          error: cause instanceof Error ? cause.message : String(cause),
        }));
      }
    },
    async saveAs(documentId: string, relativePath: string) {
      const document = get({ subscribe }).open.find((entry) => entry.id === documentId);
      if (!document) return;
      try {
        await service.write({
          rootId: document.rootId,
          relativePath,
          text: document.text,
          lineEnding: document.editorConfig.endOfLine ?? document.lineEnding,
          encoding: document.encoding,
          hadBom: document.hadBom,
          insertFinalNewline: document.editorConfig.insertFinalNewline,
        });
        await this.open(document.rootId, relativePath);
      } catch (cause) {
        update((state) => ({
          ...state,
          error: cause instanceof Error ? cause.message : String(cause),
        }));
      }
    },
    async applyFilesystemEvent(event: FilesystemEvent) {
      const state = get({ subscribe });
      const renamed = event.previousRelativePath
        ? state.open.find(
            (document) =>
              document.rootId === event.rootId &&
              document.relativePath === event.previousRelativePath,
          )
        : undefined;
      if (renamed && event.kind === "rename") {
        if (renamed.dirty) {
          update((current) => ({
            ...current,
            open: current.open.map((document) =>
              document.id === renamed.id
                ? {
                    ...document,
                    relativePath: event.relativePath,
                    externallyModified: true,
                    missingOnDisk: false,
                  }
                : document,
            ),
          }));
        } else {
          await this.reloadPath(renamed.id, event.relativePath);
        }
        return;
      }
      const document = state.open.find(
        (entry) =>
          entry.rootId === event.rootId && entry.relativePath === event.relativePath,
      );
      if (!document) return;
      if (event.kind === "remove") {
        update((current) => ({
          ...current,
          open: current.open.map((entry) =>
            entry.id === document.id
              ? { ...entry, externallyModified: true, missingOnDisk: true }
              : entry,
          ),
        }));
      } else if (event.revision && event.revision === document.diskRevision) {
        // Ignore the app's own atomic save and duplicate/stale watcher events.
      } else if (document.dirty) {
        this.markExternallyModified(document.id);
      } else {
        await this.reload(document.id);
      }
    },
    async reloadPath(documentId: string, relativePath: string) {
      const document = get({ subscribe }).open.find((entry) => entry.id === documentId);
      if (!document) return;
      try {
        const loaded = await service.read(document.rootId, relativePath);
        update((state) => {
          const replacement: EditorDocument = {
            ...loaded,
            baselineText: loaded.text,
            changeVersion: document.changeVersion,
            missingOnDisk: false,
            viewState: document.viewState,
          };
          return {
            ...state,
            error: "",
            open: state.open.map((entry) => (entry.id === documentId ? replacement : entry)),
            activeDocumentId:
              state.activeDocumentId === documentId ? replacement.id : state.activeDocumentId,
          };
        });
      } catch (cause) {
        update((current) => ({
          ...current,
          error: cause instanceof Error ? cause.message : String(cause),
        }));
      }
    },
    reset() {
      set(initialState);
    },
  };
}

export const documentsStore = createDocumentsStore();
