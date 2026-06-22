import {
  layoutSchemaVersion,
  maxPanelSize,
  minPanelSize,
  type DockEdge,
  type DockLayout,
  type PanelId,
  type PanelPlacement,
} from "$lib/types/layout";
import { settingsService } from "./settings";

export const defaultLayout: DockLayout = {
  schemaVersion: layoutSchemaVersion,
  activePanelByEdge: { left: "explorer" },
  panels: [
    { panelId: "explorer", edge: "left", order: 0, size: 250, visible: true },
    { panelId: "outline", edge: "left", order: 1, size: 250, visible: false },
    { panelId: "source-control", edge: "left", order: 2, size: 250, visible: false },
    { panelId: "settings", edge: "left", order: 3, size: 250, visible: false },
  ],
};

export interface LayoutService {
  normalize(layout: DockLayout): DockLayout;
  save(layout: DockLayout): Promise<void>;
  reset(): DockLayout;
}

const edges: DockEdge[] = ["left", "right", "top", "bottom"];
const panelIds: PanelId[] = ["explorer", "outline", "source-control", "settings"];

function isPlacement(value: unknown): value is PanelPlacement {
  if (!value || typeof value !== "object") return false;
  const placement = value as Partial<PanelPlacement>;
  return (
    panelIds.includes(placement.panelId as PanelId) &&
    edges.includes(placement.edge as DockEdge) &&
    Number.isInteger(placement.order) &&
    (placement.order ?? -1) >= 0 &&
    typeof placement.size === "number" &&
    Number.isFinite(placement.size) &&
    typeof placement.visible === "boolean"
  );
}

function isLayout(value: unknown): value is DockLayout {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<DockLayout>;
  const activePanelByEdge = candidate.activePanelByEdge;
  const activePanelsValid =
    !!activePanelByEdge &&
    typeof activePanelByEdge === "object" &&
    Object.entries(activePanelByEdge).every(
      ([edge, panelId]) =>
        edges.includes(edge as DockEdge) && panelIds.includes(panelId as PanelId),
    );
  const placementsValid =
    Array.isArray(candidate.panels) &&
    candidate.panels.length === panelIds.length &&
    candidate.panels.every(isPlacement) &&
    new Set(candidate.panels.map((panel) => panel.panelId)).size === panelIds.length &&
    panelIds.every((panelId) => candidate.panels?.some((panel) => panel.panelId === panelId));
  return (
    candidate.schemaVersion === layoutSchemaVersion &&
    activePanelsValid &&
    placementsValid
  );
}

function normalize(layout: DockLayout): DockLayout {
  const panels = layout.panels.map((panel) => ({
    ...panel,
    size: Math.min(maxPanelSize, Math.max(minPanelSize, panel.size)),
  }));

  for (const edge of edges) {
    panels
      .filter((panel) => panel.edge === edge)
      .sort((left, right) => left.order - right.order)
      .forEach((panel, order) => (panel.order = order));
  }

  const activePanelByEdge = { ...layout.activePanelByEdge };
  for (const edge of edges) {
    const visible = panels.filter((panel) => panel.edge === edge && panel.visible);
    const active = activePanelByEdge[edge];
    if (!active || !visible.some((panel) => panel.panelId === active)) {
      if (visible[0]) activePanelByEdge[edge] = visible[0].panelId;
      else delete activePanelByEdge[edge];
    }
  }

  return {
    ...layout,
    activePanelByEdge,
    panels,
  };
}

let saveQueue = Promise.resolve();

export const layoutService: LayoutService = {
  normalize(layout) {
    return isLayout(layout) ? normalize(layout) : structuredClone(defaultLayout);
  },
  save(layout) {
    saveQueue = saveQueue
      .catch(() => {})
      .then(() => settingsService.updateLayout(normalize(layout)));
    return saveQueue;
  },
  reset() {
    return structuredClone(defaultLayout);
  },
};
