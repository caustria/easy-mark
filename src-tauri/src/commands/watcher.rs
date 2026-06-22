use std::sync::Mutex;

use tauri::AppHandle;

use crate::state::recover_lock;
use crate::watcher::WatcherManager;
use crate::workspace::WorkspaceRegistry;

#[tauri::command(rename_all = "camelCase")]
pub fn start_watcher(
    root_id: String,
    app: AppHandle,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
    watchers: tauri::State<Mutex<WatcherManager>>,
) -> Result<(), String> {
    let root = recover_lock(registry.inner()).root_owned(&root_id)?;
    recover_lock(watchers.inner()).start(app, root_id, root)
}

#[tauri::command(rename_all = "camelCase")]
pub fn stop_watcher(
    root_id: String,
    watchers: tauri::State<Mutex<WatcherManager>>,
) -> Result<(), String> {
    recover_lock(watchers.inner()).stop(&root_id);
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn rescan_workspace(
    root_id: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<(), String> {
    recover_lock(registry.inner()).root(&root_id)?;
    Ok(())
}
