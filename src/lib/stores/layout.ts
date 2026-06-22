import { writable } from "svelte/store";
import { layoutService } from "$lib/services/layout";
import {
  maxPanelSize,
  minPanelSize,
  type DockEdge,
  type DockLayout,
  type PanelId,
} from "$lib/types/layout";

const allEdges: DockEdge[] = ["left", "right", "top", "bottom"];

function createLayoutStore() {
  const { subscribe, set, update } = writable<DockLayout>(structuredClone(layoutService.reset()));
  // Panels hidden by the most recent "toggle all panels off" so they can be
  // restored when toggled back on.
  let lastVisible: PanelId[] = [];

  function persist(mutator: (layout: DockLayout) => DockLayout) {
    update((layout) => {
      const next = mutator(layout);
      void layoutService.save(next).catch(() => {});
      return next;
    });
  }

  function nextActive(layout: DockLayout, edge: DockEdge, excluding?: PanelId) {
    return layout.panels
      .filter(
        (panel) => panel.edge === edge && panel.visible && panel.panelId !== excluding,
      )
      .sort((left, right) => left.order - right.order)[0]?.panelId;
  }

  return {
    subscribe,
    initialize(layout: DockLayout) {
      set(layoutService.normalize(layout));
    },
    setActivePanel(edge: DockEdge, panelId: PanelId) {
      persist((layout) => ({
        ...layout,
        activePanelByEdge: { ...layout.activePanelByEdge, [edge]: panelId },
      }));
    },
    togglePanel(panelId: PanelId) {
      persist((layout) => {
        const placement = layout.panels.find((panel) => panel.panelId === panelId);
        if (!placement) return layout;
        const isActive = layout.activePanelByEdge[placement.edge] === panelId;
        const visible = !(placement.visible && isActive);
        const panels = layout.panels.map((panel) =>
          panel.panelId === panelId ? { ...panel, visible } : panel,
        );
        const activePanelByEdge = { ...layout.activePanelByEdge };
        if (visible) {
          activePanelByEdge[placement.edge] = panelId;
        } else {
          const next = nextActive({ ...layout, panels }, placement.edge, panelId);
          if (next) activePanelByEdge[placement.edge] = next;
          else delete activePanelByEdge[placement.edge];
        }
        return { ...layout, panels, activePanelByEdge };
      });
    },
    hidePanel(panelId: PanelId) {
      persist((layout) => {
        const placement = layout.panels.find((panel) => panel.panelId === panelId);
        if (!placement || !placement.visible) return layout;
        const panels = layout.panels.map((panel) =>
          panel.panelId === panelId ? { ...panel, visible: false } : panel,
        );
        const activePanelByEdge = { ...layout.activePanelByEdge };
        if (activePanelByEdge[placement.edge] === panelId) {
          const next = nextActive({ ...layout, panels }, placement.edge, panelId);
          if (next) activePanelByEdge[placement.edge] = next;
          else delete activePanelByEdge[placement.edge];
        }
        return { ...layout, panels, activePanelByEdge };
      });
    },
    movePanel(panelId: PanelId, edge: DockEdge) {
      persist((layout) => {
        const placement = layout.panels.find((panel) => panel.panelId === panelId);
        if (!placement) return layout;
        const oldEdge = placement.edge;
        const order =
          Math.max(
            -1,
            ...layout.panels
              .filter((panel) => panel.edge === edge && panel.panelId !== panelId)
              .map((panel) => panel.order),
          ) + 1;
        const panels = layout.panels.map((panel) =>
          panel.panelId === panelId
            ? { ...panel, edge, order, visible: true }
            : panel,
        );
        const activePanelByEdge = { ...layout.activePanelByEdge };
        activePanelByEdge[edge] = panelId;
        if (oldEdge !== edge && layout.activePanelByEdge[oldEdge] === panelId) {
          const next = nextActive({ ...layout, panels }, oldEdge, panelId);
          if (next) activePanelByEdge[oldEdge] = next;
          else delete activePanelByEdge[oldEdge];
        }
        return { ...layout, panels, activePanelByEdge };
      });
    },
    resizePanel(panelId: PanelId, size: number) {
      persist((layout) => ({
        ...layout,
        panels: layout.panels.map((panel) =>
          panel.panelId === panelId
            ? {
                ...panel,
                size: Math.min(maxPanelSize, Math.max(minPanelSize, Math.round(size))),
              }
            : panel,
        ),
      }));
    },
    reset() {
      const layout = layoutService.reset();
      set(layout);
      void layoutService.save(layout).catch(() => {});
    },
    // Collapse every visible panel; toggling again restores the set that was
    // hidden (falling back to the Explorer if nothing was remembered).
    toggleAllPanels() {
      persist((layout) => {
        const visible = layout.panels.filter((panel) => panel.visible);
        if (visible.length > 0) {
          lastVisible = visible.map((panel) => panel.panelId);
          return {
            ...layout,
            panels: layout.panels.map((panel) => ({ ...panel, visible: false })),
            activePanelByEdge: {},
          };
        }
        const restore = lastVisible.length > 0 ? lastVisible : (["explorer"] as PanelId[]);
        const panels = layout.panels.map((panel) =>
          restore.includes(panel.panelId) ? { ...panel, visible: true } : panel,
        );
        const activePanelByEdge: Partial<Record<DockEdge, PanelId>> = {};
        for (const edge of allEdges) {
          const first = panels
            .filter((panel) => panel.edge === edge && panel.visible)
            .sort((left, right) => left.order - right.order)[0];
          if (first) activePanelByEdge[edge] = first.panelId;
        }
        return { ...layout, panels, activePanelByEdge };
      });
    },
  };
}

export const layoutStore = createLayoutStore();
