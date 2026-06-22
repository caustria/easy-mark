import {
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  completionKeymap,
} from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { html } from "@codemirror/lang-html";
import { markdown } from "@codemirror/lang-markdown";
import {
  bracketMatching,
  defaultHighlightStyle,
  foldGutter,
  foldKeymap,
  indentOnInput,
  indentUnit,
  syntaxHighlighting,
} from "@codemirror/language";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { EditorState, type Extension } from "@codemirror/state";
import {
  EditorView,
  drawSelection,
  dropCursor,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
  rectangularSelection,
} from "@codemirror/view";
import type { EditableDocumentFormat } from "$lib/types/document";
import type { EditorConfig } from "$lib/types/document";
import type { AppSettings } from "$lib/types/settings";

export type EditorCommands = {
  onChange: (text: string) => void;
  onCursor: (offset: number) => void;
};

/**
 * Language support per supported format. MDX has no first-class CodeMirror
 * mode yet; per the outline's MDX safety decision we treat it as Markdown so
 * the prose highlights and the JSX/component syntax remains inert source.
 */
export function languageFor(format: EditableDocumentFormat): Extension {
  switch (format) {
    case "html":
      return html();
    case "markdown":
    case "mdx":
      return markdown();
    case "text":
    default:
      return [];
  }
}

// Theme is expressed through CSS custom properties (defined in app.css) so the
// editor follows the application light/dark themes without rebuilding here.
export const appTheme = EditorView.theme({
  "&": {
    height: "100%",
    color: "var(--em-editor-fg)",
    backgroundColor: "var(--em-editor-bg)",
    fontSize: "var(--em-editor-font-size)",
  },
  ".cm-content": {
    fontFamily: "var(--em-editor-font-family)",
    caretColor: "var(--em-editor-caret)",
  },
  ".cm-scroller": {
    fontFamily: "var(--em-editor-font-family)",
    lineHeight: "1.55",
    minWidth: "0",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-gutters": {
    color: "var(--em-editor-gutter-fg)",
    backgroundColor: "var(--em-editor-gutter-bg)",
    border: "none",
  },
  ".cm-activeLineGutter": { backgroundColor: "var(--em-editor-active-line)" },
  ".cm-activeLine": { backgroundColor: "var(--em-editor-active-line)" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--em-editor-caret)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection": {
    backgroundColor: "var(--em-editor-selection)",
  },
  ".cm-selectionMatch": { backgroundColor: "var(--em-editor-match)" },
  ".cm-panels": {
    backgroundColor: "var(--em-editor-gutter-bg)",
    color: "var(--em-editor-fg)",
  },
  ".cm-searchMatch": { backgroundColor: "var(--em-editor-match)" },
  ".cm-searchMatch.cm-searchMatch-selected": { backgroundColor: "var(--em-editor-selection)" },
});

export function buildExtensions(
  format: EditableDocumentFormat,
  editorConfig: EditorConfig,
  settings: AppSettings,
  degradedMode: boolean,
  commands: EditorCommands,
  additionalExtensions: Extension[] = [],
): Extension[] {
  const indentSize = Math.max(
    1,
    Math.min(16, editorConfig.indentSize ?? editorConfig.tabWidth ?? settings.editorTabSize),
  );
  const indentation = editorConfig.indentStyle === "tab" ? "\t" : " ".repeat(indentSize);
  const scrollTheme = EditorView.theme({
    ".cm-scroller": {
      overflowY: "scroll",
      overflowX: settings.editorWordWrap ? "hidden" : "auto",
    },
    ...(settings.editorWordWrap
      ? {
          ".cm-content": { minWidth: "0" },
          ".cm-line": {
            overflowWrap: "anywhere",
            wordBreak: "break-word",
          },
        }
      : {
          ".cm-content": { minWidth: "max-content" },
          ".cm-line": { minWidth: "max-content" },
        }),
  });
  const essential = [
    lineNumbers(),
    highlightSpecialChars(),
    history(),
    drawSelection(),
    dropCursor(),
    EditorState.allowMultipleSelections.of(true),
    EditorState.tabSize.of(editorConfig.tabWidth ?? settings.editorTabSize ?? indentSize),
    indentUnit.of(indentation),
    rectangularSelection(),
    highlightActiveLine(),
    highlightSelectionMatches(),
    keymap.of([
      ...defaultKeymap,
      ...searchKeymap,
      ...historyKeymap,
      indentWithTab,
    ]),
    appTheme,
    scrollTheme,
    ...(settings.editorWordWrap ? [EditorView.lineWrapping] : []),
    ...additionalExtensions,
    EditorView.updateListener.of((update) => {
      if (update.docChanged) {
        commands.onChange(update.state.doc.toString());
      }
      if (update.selectionSet || update.docChanged) {
        commands.onCursor(update.state.selection.main.head);
      }
    }),
  ];
  if (degradedMode) return essential;
  return [
    ...essential,
    highlightActiveLineGutter(),
    foldGutter(),
    indentOnInput(),
    syntaxHighlighting(defaultHighlightStyle, { fallback: true }),
    bracketMatching(),
    closeBrackets(),
    autocompletion(),
    keymap.of([...closeBracketsKeymap, ...foldKeymap, ...completionKeymap]),
    languageFor(format),
  ];
}
