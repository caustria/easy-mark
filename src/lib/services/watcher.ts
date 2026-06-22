import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { FilesystemEvent } from "$lib/types/filesystem";

export interface WatcherService {
  start(rootId: string): Promise<void>;
  stop(rootId: string): Promise<void>;
  rescan(rootId: string): Promise<void>;
  subscribe(handler: (event: FilesystemEvent) => void): Promise<UnlistenFn>;
  subscribeErrors(handler: (message: string) => void): Promise<UnlistenFn>;
}

export const watcherService: WatcherService = {
  start(rootId) {
    return invoke("start_watcher", { rootId });
  },
  stop(rootId) {
    return invoke("stop_watcher", { rootId });
  },
  rescan(rootId) {
    return invoke("rescan_workspace", { rootId });
  },
  async subscribe(handler) {
    return listen<FilesystemEvent>("workspace-fs-event", (event) => handler(event.payload));
  },
  async subscribeErrors(handler) {
    return listen<string>("workspace-watcher-error", (event) => handler(event.payload));
  },
};
