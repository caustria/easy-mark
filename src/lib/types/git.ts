export type GitStatusCode =
  | "unmodified"
  | "added"
  | "modified"
  | "deleted"
  | "renamed"
  | "copied"
  | "untracked"
  | "ignored"
  | "conflicted";

export type GitFileStatus = {
  relativePath: string;
  originalRelativePath?: string;
  indexStatus: GitStatusCode;
  worktreeStatus: GitStatusCode;
};

export type GitRepositoryStatus = {
  id: string;
  rootId: string;
  repositoryRoot: string;
  branch: string | null;
  head: string | null;
  files: GitFileStatus[];
};

export type GitStatusResponse = {
  gitAvailable: boolean;
  repository?: GitRepositoryStatus;
  error?: string;
};

export type GitOperationResult = {
  message: string;
  changedPaths: string[];
};

export type GitFileVersions = {
  relativePath: string;
  head?: string;
  index?: string;
  worktree?: string;
};

export type GitComparisonMode = "head-worktree" | "head-index" | "index-worktree";

export type GitDiffSelection = {
  file: GitFileStatus;
  versions: GitFileVersions;
  mode: GitComparisonMode;
};
