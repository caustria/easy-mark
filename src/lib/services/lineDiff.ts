import type { LineChangeHunk, LineDiffResult } from "$lib/types/diff";

export class LineDiffWorker {
  private worker: Worker | null = null;
  private requestId = 0;
  private pending = new Map<
    number,
    { resolve: (hunks: LineChangeHunk[]) => void; reject: (reason: unknown) => void }
  >();

  private ensureWorker(): Worker {
    if (this.worker) return this.worker;
    this.worker = new Worker(new URL("../workers/lineDiff.worker.ts", import.meta.url), {
      type: "module",
    });
    this.worker.onmessage = (event: MessageEvent<LineDiffResult>) => {
      const pending = this.pending.get(event.data.requestId);
      if (!pending) return;
      this.pending.delete(event.data.requestId);
      pending.resolve(event.data.hunks);
    };
    this.worker.onerror = (event) => {
      for (const pending of this.pending.values()) {
        pending.reject(new Error(event.message || "Line diff worker failed"));
      }
      this.pending.clear();
    };
    return this.worker;
  }

  compare(original: string, current: string): Promise<LineChangeHunk[]> {
    const requestId = ++this.requestId;
    const worker = this.ensureWorker();
    return new Promise((resolve, reject) => {
      this.pending.set(requestId, { resolve, reject });
      worker.postMessage({ requestId, original, current });
    });
  }

  destroy() {
    this.worker?.terminate();
    this.worker = null;
    for (const pending of this.pending.values()) {
      pending.reject(new Error("Line diff worker stopped"));
    }
    this.pending.clear();
  }
}
