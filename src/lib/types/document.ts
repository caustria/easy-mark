import type { DocumentFormat } from "./workspace";

export type EditableDocumentFormat = Exclude<DocumentFormat, "unsupported">;

export type LineEnding = "lf" | "crlf";
export type IndentStyle = "space" | "tab";

export type EditorConfig = {
  indentStyle?: IndentStyle;
  indentSize?: number;
  tabWidth?: number;
  endOfLine?: LineEnding;
  insertFinalNewline?: boolean;
};

export type OpenDocument = {
  id: string;
  rootId: string;
  relativePath: string;
  format: EditableDocumentFormat;
  text: string;
  encoding: string;
  hadBom: boolean;
  lineEnding: LineEnding;
  editorConfig: EditorConfig;
  degradedMode: boolean;
  diskRevision: string;
  dirty: boolean;
  externallyModified: boolean;
};

export type WriteDocumentRequest = {
  rootId: string;
  relativePath: string;
  text: string;
  lineEnding?: LineEnding;
  encoding: string;
  hadBom: boolean;
  insertFinalNewline?: boolean;
  expectedRevision?: string;
};
