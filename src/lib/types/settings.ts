import type { DockLayout } from "./layout";

export type ThemeId = "nord" | "true-black" | "white" | "sepia";
export type ThemePreference = "system" | ThemeId;
export type AutosaveMode = "off" | "after-delay";
export type PreviewMode = "split" | "preview-only" | "live";
export type SplitOrientation = "vertical" | "horizontal";

export type AppSettings = {
  theme: ThemePreference;
  systemLightTheme: ThemeId;
  systemDarkTheme: ThemeId;
  editorFontSize: number;
  editorFontFamily: string;
  editorTabSize: number;
  editorWordWrap: boolean;
  reopenLastWorkspace: boolean;
  experimentalMdx: boolean;
  defaultFullFileMode: boolean;
  showHiddenFiles: boolean;
  respectIgnoredFiles: boolean;
  autosave: AutosaveMode;
  autosaveDelayMs: number;
  previewMode: PreviewMode;
  splitOrientation: SplitOrientation;
  splitRatio: number;
  /** VS Code-style window zoom level; each step scales the whole UI by 10%. */
  uiZoomLevel: number;
  keyboardShortcuts: Record<string, string>;
};

export type PersistedState = {
  schemaVersion: number;
  settings: AppSettings;
  recentWorkspaces: string[];
  lastWorkspace: string | null;
  layout: DockLayout;
};

export type AppStateResponse = {
  state: PersistedState;
  recovered: boolean;
};
