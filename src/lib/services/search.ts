import { invoke } from "@tauri-apps/api/core";
import type { WorkspaceSearchPage, WorkspaceSearchRequest } from "$lib/types/search";

export const searchService = {
  search(request: WorkspaceSearchRequest): Promise<WorkspaceSearchPage> {
    return invoke("search_workspace", { request });
  },
  cancel(requestId: string): Promise<void> {
    return invoke("cancel_workspace_search", { requestId });
  },
};
