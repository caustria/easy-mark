/// <reference lib="webworker" />

import { Text } from "@codemirror/state";
import { Chunk } from "@codemirror/merge";
import type { LineChangeHunk, LineDiffResult } from "$lib/types/diff";

type LineDiffRequest = {
  requestId: number;
  original: string;
  current: string;
};

function textDocument(value: string): Text {
  return Text.of(value.split("\n"));
}

function lineNumberAt(document: Text, position: number): number {
  return document.lineAt(Math.max(0, Math.min(position, document.length))).number;
}

function endLine(document: Text, from: number, to: number): number {
  if (to <= from) return lineNumberAt(document, from);
  return lineNumberAt(document, Math.max(from, Math.min(document.length, to - 1)));
}

self.onmessage = (event: MessageEvent<LineDiffRequest>) => {
  const { requestId, original, current } = event.data;
  const a = textDocument(original);
  const b = textDocument(current);
  const hunks: LineChangeHunk[] = Chunk.build(a, b, {
    scanLimit: 5000,
    timeout: 150,
  }).map((chunk, index) => {
    const kind =
      chunk.fromA === chunk.toA
        ? "added"
        : chunk.fromB === chunk.toB
          ? "deleted"
          : "modified";
    return {
      id: `${requestId}:${index}:${chunk.fromA}:${chunk.fromB}`,
      kind,
      fromA: chunk.fromA,
      toA: chunk.toA,
      fromB: chunk.fromB,
      toB: chunk.toB,
      startLineA: lineNumberAt(a, chunk.fromA),
      endLineA: endLine(a, chunk.fromA, chunk.toA),
      startLineB: lineNumberAt(b, chunk.fromB),
      endLineB: endLine(b, chunk.fromB, chunk.toB),
      originalText: original.slice(chunk.fromA, Math.min(chunk.toA, original.length)),
      currentText: current.slice(chunk.fromB, Math.min(chunk.toB, current.length)),
      precise: chunk.precise,
    };
  });
  const result: LineDiffResult = { requestId, hunks };
  self.postMessage(result);
};
