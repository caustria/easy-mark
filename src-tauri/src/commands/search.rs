use std::sync::Mutex;

use crate::models::{WorkspaceSearchPage, WorkspaceSearchRequest};
use crate::search::{self, SearchManager};
use crate::state::recover_lock;
use crate::workspace::WorkspaceRegistry;

#[tauri::command]
pub async fn search_workspace(
    request: WorkspaceSearchRequest,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
    searches: tauri::State<'_, Mutex<SearchManager>>,
) -> Result<WorkspaceSearchPage, String> {
    let root = recover_lock(registry.inner()).root_owned(&request.root_id)?;
    let cancelled = recover_lock(searches.inner()).begin(&request.request_id);
    let request_id = request.request_id.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        search::search(&root, &request, cancelled.as_ref())
    })
    .await
    .map_err(|error| format!("Search worker failed: {error}"))?;
    recover_lock(searches.inner()).finish(&request_id);
    result
}

#[tauri::command(rename_all = "camelCase")]
pub fn cancel_workspace_search(request_id: String, searches: tauri::State<Mutex<SearchManager>>) {
    recover_lock(searches.inner()).cancel(&request_id);
}
