export type LineChangeKind = "added" | "modified" | "deleted";

export type LineChangeHunk = {
  id: string;
  kind: LineChangeKind;
  fromA: number;
  toA: number;
  fromB: number;
  toB: number;
  startLineA: number;
  endLineA: number;
  startLineB: number;
  endLineB: number;
  originalText: string;
  currentText: string;
  precise: boolean;
};

export type LineDiffResult = {
  requestId: number;
  hunks: LineChangeHunk[];
};
