import {
  RangeSet,
  RangeSetBuilder,
  StateEffect,
  StateField,
  type Extension,
} from "@codemirror/state";
import {
  EditorView,
  GutterMarker,
  gutter,
  type ViewUpdate,
} from "@codemirror/view";
import type { LineChangeHunk } from "$lib/types/diff";

class ChangeMarker extends GutterMarker {
  readonly elementClass: string;

  constructor(
    readonly hunk: LineChangeHunk,
    readonly inspect: (hunk: LineChangeHunk) => void,
  ) {
    super();
    this.elementClass = `cm-change-marker cm-change-${hunk.kind}`;
  }

  toDOM() {
    const marker = document.createElement("span");
    marker.className = this.elementClass;
    marker.textContent =
      this.hunk.kind === "added" ? "+" : this.hunk.kind === "deleted" ? "−" : "•";
    marker.title = `${
      this.hunk.kind === "added"
        ? "Added"
        : this.hunk.kind === "deleted"
          ? "Deleted"
          : "Modified"
    } since HEAD — click to inspect`;
    marker.setAttribute("aria-label", marker.title);
    marker.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      this.inspect(this.hunk);
    });
    return marker;
  }
}

export type ChangeGutterController = {
  extension: Extension;
  setHunks(view: EditorView, hunks: LineChangeHunk[]): void;
  next(view: EditorView): LineChangeHunk | null;
  previous(view: EditorView): LineChangeHunk | null;
  reveal(view: EditorView, hunk: LineChangeHunk): void;
};

export function createChangeGutter(
  inspect: (hunk: LineChangeHunk) => void,
): ChangeGutterController {
  const setHunksEffect = StateEffect.define<LineChangeHunk[]>();
  const hunksField = StateField.define<LineChangeHunk[]>({
    create: () => [],
    update(value, transaction) {
      if (transaction.docChanged) value = [];
      for (const effect of transaction.effects) {
        if (effect.is(setHunksEffect)) value = effect.value;
      }
      return value;
    },
  });
  const markersField = StateField.define<RangeSet<GutterMarker>>({
    create: () => RangeSet.empty,
    update(value, transaction) {
      if (!transaction.docChanged && !transaction.effects.some((effect) => effect.is(setHunksEffect))) {
        return value;
      }
      const hunks = transaction.state.field(hunksField);
      const builder = new RangeSetBuilder<GutterMarker>();
      const byPosition = new Map<number, LineChangeHunk>();
      for (const hunk of hunks) {
        const position = Math.max(0, Math.min(hunk.fromB, transaction.state.doc.length));
        const line = transaction.state.doc.lineAt(position);
        const existing = byPosition.get(line.from);
        if (!existing || existing.kind === "added") byPosition.set(line.from, hunk);
      }
      for (const [position, hunk] of [...byPosition].sort((left, right) => left[0] - right[0])) {
        builder.add(position, position, new ChangeMarker(hunk, inspect));
      }
      return builder.finish();
    },
  });

  function reveal(view: EditorView, hunk: LineChangeHunk) {
    const position = Math.max(0, Math.min(hunk.fromB, view.state.doc.length));
    view.dispatch({
      selection: { anchor: position },
      effects: EditorView.scrollIntoView(position, { y: "center" }),
    });
    inspect(hunk);
    view.focus();
  }

  function move(view: EditorView, direction: 1 | -1): LineChangeHunk | null {
    const hunks = view.state.field(hunksField);
    if (!hunks.length) return null;
    const position = view.state.selection.main.head;
    const ordered = [...hunks].sort((left, right) => left.fromB - right.fromB);
    const target =
      direction === 1
        ? ordered.find((hunk) => hunk.fromB > position) ?? ordered[0]
        : [...ordered].reverse().find((hunk) => hunk.fromB < position) ?? ordered.at(-1)!;
    reveal(view, target);
    return target;
  }

  return {
    extension: [
      hunksField,
      markersField,
      gutter({
        class: "cm-change-gutter",
        markers: (view) => view.state.field(markersField),
        lineMarkerChange: (update: ViewUpdate) =>
          update.docChanged ||
          update.transactions.some((transaction) =>
            transaction.effects.some((effect) => effect.is(setHunksEffect)),
          ),
      }),
    ],
    setHunks(view, hunks) {
      view.dispatch({ effects: setHunksEffect.of(hunks) });
    },
    next(view) {
      return move(view, 1);
    },
    previous(view) {
      return move(view, -1);
    },
    reveal,
  };
}
