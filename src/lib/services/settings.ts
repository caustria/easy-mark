import { invoke } from "@tauri-apps/api/core";
import type { AppSettings, AppStateResponse } from "$lib/types/settings";
import type { DockLayout } from "$lib/types/layout";

export interface SettingsService {
  getState(): Promise<AppStateResponse>;
  update(settings: AppSettings): Promise<void>;
  updateLayout(layout: DockLayout): Promise<void>;
}

export const settingsService: SettingsService = {
  getState() {
    return invoke("get_app_state");
  },
  update(settings) {
    return invoke("update_settings", { settings });
  },
  updateLayout(layout) {
    return invoke("update_layout", { layout });
  },
};
