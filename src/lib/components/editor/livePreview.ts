import { syntaxTree } from "@codemirror/language";
import { type Extension, type Range, StateEffect } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";

/**
 * Obsidian-style in-editor live preview for Markdown/MDX (outline §25, Phase 16).
 *
 * A view plugin walks the Lezer Markdown tree over the visible ranges and
 * decorates it so the document reads as rendered prose: formatting marks are
 * hidden, inline spans are styled, images render inline, and horizontal rules
 * become dividers. The line (or lines) intersecting the selection are left as
 * raw source so the block under the cursor can be edited directly — everything
 * else stays rendered. The document text is never mutated; only decorations
 * change, so saving, diffing, and the outline keep seeing the real source.
 *
 * Active content is never executed here: images resolve through the same
 * root-validating loaders the preview pane uses, and no HTML is injected.
 */

/** Resolve a Markdown image target to a displayable URL, or null if blocked. */
export type LivePreviewImageResolver = (target: string) => Promise<string | null>;

export type LivePreviewOptions = {
  resolveImage: LivePreviewImageResolver;
};

// Dispatched after an async image finishes resolving so the plugin rebuilds.
const refreshLivePreview = StateEffect.define<null>();

const hideMark = Decoration.replace({});
const boldMark = Decoration.mark({ class: "cm-em-bold" });
const italicMark = Decoration.mark({ class: "cm-em-italic" });
const strikeMark = Decoration.mark({ class: "cm-em-strike" });
const codeMark = Decoration.mark({ class: "cm-em-code" });
const linkMark = Decoration.mark({ class: "cm-em-link" });
const quoteLine = Decoration.line({ class: "cm-em-quote" });

class ImageWidget extends WidgetType {
  constructor(
    readonly src: string | null,
    readonly alt: string,
  ) {
    super();
  }

  eq(other: ImageWidget): boolean {
    return other.src === this.src && other.alt === this.alt;
  }

  toDOM(): HTMLElement {
    if (this.src) {
      const image = document.createElement("img");
      image.className = "cm-em-image";
      image.src = this.src;
      image.alt = this.alt;
      return image;
    }
    const pending = document.createElement("span");
    pending.className = "cm-em-image-pending";
    pending.textContent = this.alt ? `🖼 ${this.alt}` : "🖼 image";
    return pending;
  }

  ignoreEvent(): boolean {
    return false;
  }
}

class RuleWidget extends WidgetType {
  eq(): boolean {
    return true;
  }

  toDOM(): HTMLElement {
    const rule = document.createElement("span");
    rule.className = "cm-em-hr";
    return rule;
  }
}

function headingLevel(name: string): number {
  const level = Number(name.slice("ATXHeading".length));
  return Number.isFinite(level) && level >= 1 && level <= 6 ? level : 1;
}

export function createLivePreview(options: LivePreviewOptions): Extension {
  return ViewPlugin.define(
    (view) => new LivePreviewPlugin(view, options),
    { decorations: (plugin) => plugin.decorations },
  );
}

class LivePreviewPlugin {
  decorations: DecorationSet;
  // Resolved image URL by raw target (null = resolution failed/blocked).
  private readonly images = new Map<string, string | null>();
  private readonly inflight = new Set<string>();

  constructor(
    view: EditorView,
    private readonly options: LivePreviewOptions,
  ) {
    this.decorations = this.build(view);
  }

  update(update: ViewUpdate): void {
    const refreshed = update.transactions.some((transaction) =>
      transaction.effects.some((effect) => effect.is(refreshLivePreview)),
    );
    if (update.docChanged || update.viewportChanged || update.selectionSet || refreshed) {
      this.decorations = this.build(update.view);
    }
  }

  private requestImage(view: EditorView, target: string): void {
    if (this.images.has(target) || this.inflight.has(target)) return;
    this.inflight.add(target);
    // resolveImage is async, so this `then` always runs after the current
    // update settles — dispatching the refresh effect here is safe.
    void this.options
      .resolveImage(target)
      .then((src) => this.images.set(target, src))
      .catch(() => this.images.set(target, null))
      .finally(() => {
        this.inflight.delete(target);
        view.dispatch({ effects: refreshLivePreview.of(null) });
      });
  }

  private build(view: EditorView): DecorationSet {
    const decorations: Range<Decoration>[] = [];
    const { state } = view;
    const { doc } = state;

    // Lines intersecting any selection reveal their raw source for editing.
    const revealed = new Set<number>();
    for (const range of state.selection.ranges) {
      const first = doc.lineAt(range.from).number;
      const last = doc.lineAt(range.to).number;
      for (let line = first; line <= last; line += 1) revealed.add(line);
    }
    const isRevealed = (from: number, to: number): boolean => {
      const first = doc.lineAt(from).number;
      const last = doc.lineAt(to).number;
      for (let line = first; line <= last; line += 1) {
        if (revealed.has(line)) return true;
      }
      return false;
    };

    for (const { from, to } of view.visibleRanges) {
      syntaxTree(state).iterate({
        from,
        to,
        enter: (node) => {
          const name = node.name;
          const hidden = isRevealed(node.from, node.to);

          if (name.startsWith("ATXHeading")) {
            if (!hidden) {
              decorations.push(
                Decoration.line({ class: `cm-em-h${headingLevel(name)}` }).range(
                  doc.lineAt(node.from).from,
                ),
              );
            }
            return;
          }

          if (name === "HeaderMark") {
            if (!hidden) {
              let end = node.to;
              if (doc.sliceString(end, end + 1) === " ") end += 1;
              if (end > node.from) decorations.push(hideMark.range(node.from, end));
            }
            return;
          }

          if (
            name === "EmphasisMark" ||
            name === "CodeMark" ||
            name === "StrikethroughMark" ||
            name === "LinkMark"
          ) {
            if (!hidden) decorations.push(hideMark.range(node.from, node.to));
            return;
          }

          if (name === "QuoteMark") {
            if (!hidden) {
              const line = doc.lineAt(node.from);
              decorations.push(quoteLine.range(line.from));
              let end = node.to;
              if (doc.sliceString(end, end + 1) === " ") end += 1;
              decorations.push(hideMark.range(node.from, Math.min(end, line.to)));
            }
            return;
          }

          if (name === "StrongEmphasis") {
            if (!hidden) decorations.push(boldMark.range(node.from, node.to));
            return;
          }
          if (name === "Emphasis") {
            if (!hidden) decorations.push(italicMark.range(node.from, node.to));
            return;
          }
          if (name === "Strikethrough") {
            if (!hidden) decorations.push(strikeMark.range(node.from, node.to));
            return;
          }
          if (name === "InlineCode") {
            if (!hidden) decorations.push(codeMark.range(node.from, node.to));
            return;
          }

          if (name === "Link") {
            if (!hidden) {
              const url = node.node.getChild("URL");
              if (url) decorations.push(linkMark.range(node.from, node.to));
            }
            return;
          }

          if (name === "URL") {
            // Hide the parenthesised target of links/images; the inline image
            // widget below replaces the whole image node, so only link URLs
            // actually reach this branch unhidden.
            if (!hidden) decorations.push(hideMark.range(node.from, node.to));
            return;
          }

          if (name === "Image") {
            if (!hidden) {
              const source = doc.sliceString(node.from, node.to);
              const alt = /^!\[([^\]]*)\]/.exec(source)?.[1] ?? "";
              const url = node.node.getChild("URL");
              const target = url ? doc.sliceString(url.from, url.to).trim() : "";
              if (target) this.requestImage(view, target);
              const resolved = target ? (this.images.get(target) ?? null) : null;
              decorations.push(
                Decoration.replace({ widget: new ImageWidget(resolved, alt) }).range(
                  node.from,
                  node.to,
                ),
              );
              return false; // do not descend into the replaced range
            }
            return;
          }

          if (name === "HorizontalRule") {
            if (!hidden) {
              const line = doc.lineAt(node.from);
              decorations.push(
                Decoration.replace({ widget: new RuleWidget() }).range(line.from, line.to),
              );
            }
            return false;
          }

          return;
        },
      });
    }

    return Decoration.set(decorations, true);
  }
}
