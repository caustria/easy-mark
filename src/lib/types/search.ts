export type WorkspaceSearchRequest = {
  requestId: string;
  rootId: string;
  query: string;
  allTextFiles: boolean;
  includeHidden: boolean;
  respectIgnored: boolean;
  cursor: number;
  limit: number;
  filenamesOnly: boolean;
};

export type WorkspaceSearchMatch = {
  relativePath: string;
  line: number;
  column: number;
  offset: number;
  preview: string;
};

export type WorkspaceSearchPage = {
  requestId: string;
  results: WorkspaceSearchMatch[];
  nextCursor: number | null;
  truncated: boolean;
};
