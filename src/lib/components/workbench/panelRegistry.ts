import type { PanelId } from "$lib/types/layout";

export type PanelDefinition = {
  id: PanelId;
  label: string;
  glyph: string;
  defaultEdge: "left" | "right";
};

export const panelRegistry: readonly PanelDefinition[] = [
  { id: "explorer", label: "Explorer", glyph: "▱", defaultEdge: "left" },
  { id: "outline", label: "Outline", glyph: "☷", defaultEdge: "left" },
  { id: "source-control", label: "Source Control", glyph: "⑂", defaultEdge: "left" },
  // Force the traditional text-style gear instead of an emoji-style glyph.
  { id: "settings", label: "Settings", glyph: "⚙︎", defaultEdge: "left" },
];

export function panelDefinition(panelId: PanelId): PanelDefinition {
  const panel = panelRegistry.find((candidate) => candidate.id === panelId);
  if (!panel) throw new Error(`Unknown panel: ${panelId}`);
  return panel;
}
