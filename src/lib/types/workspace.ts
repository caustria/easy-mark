import type { GitFileStatus } from "./git";

export type DocumentFormat = "markdown" | "mdx" | "html" | "text" | "unsupported";

export type WorkspaceRoot = {
  id: string;
  name: string;
  path: string;
};

export type Workspace = {
  id: string;
  name: string;
  roots: WorkspaceRoot[];
};

export type DroppedPath = {
  kind: "folder" | "document";
  workspacePath: string;
  relativePath?: string;
};

export type TreeNode = {
  id: string;
  rootId: string;
  name: string;
  relativePath: string;
  kind: "file" | "folder";
  format?: DocumentFormat;
  selectable: boolean;
  hasChildren?: boolean;
  childrenLoaded?: boolean;
  gitStatus?: GitFileStatus;
};

export type WorkspaceUiState = {
  initialized: boolean;
  expandedPaths: string[];
  selectedPath: string | null;
  fullFileMode: boolean;
  openEditors: PersistedEditorState[];
  activeEditor: string | null;
};

export type PersistedEditorState = {
  relativePath: string;
  selectionAnchor: number;
  selectionHead: number;
  scrollTop: number;
  scrollLeft: number;
};

export type ExplorerEntryKind = "file" | "folder";
