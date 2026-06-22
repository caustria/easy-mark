export type FilesystemEventKind = "create" | "modify" | "remove" | "rename";

export type FilesystemEvent = {
  eventId: string;
  rootId: string;
  kind: FilesystemEventKind;
  relativePath: string;
  previousRelativePath?: string;
  revision?: string;
  observedAtMs: number;
};
