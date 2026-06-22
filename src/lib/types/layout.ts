export type DockEdge = "left" | "right" | "top" | "bottom";
export type PanelId = "explorer" | "outline" | "source-control" | "settings";

export const layoutSchemaVersion = 2 as const;
export const minPanelSize = 160;
export const maxPanelSize = 720;

export type PanelPlacement = {
  panelId: PanelId;
  edge: DockEdge;
  order: number;
  size: number;
  visible: boolean;
};

export type DockLayout = {
  schemaVersion: typeof layoutSchemaVersion;
  activePanelByEdge: Partial<Record<DockEdge, PanelId>>;
  panels: PanelPlacement[];
};
