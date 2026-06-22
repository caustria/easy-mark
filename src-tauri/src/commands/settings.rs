use std::path::PathBuf;
use std::sync::Mutex;

use crate::models::{AppSettings, DockLayout, PersistedState};
use crate::state::recover_lock;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateResponse {
    pub state: PersistedState,
    pub recovered: bool,
}

#[tauri::command]
pub fn get_app_state(
    state: tauri::State<Mutex<PersistedState>>,
    recovered: tauri::State<bool>,
) -> AppStateResponse {
    AppStateResponse {
        state: recover_lock(state.inner()).clone(),
        recovered: *recovered.inner(),
    }
}

#[tauri::command]
pub fn update_settings(
    settings: AppSettings,
    state: tauri::State<Mutex<PersistedState>>,
    data_dir: tauri::State<PathBuf>,
) -> Result<(), String> {
    let mut persisted = recover_lock(state.inner());
    persisted.settings = settings.normalize();
    crate::state::save(data_dir.inner(), &persisted)
}

#[tauri::command]
pub fn update_layout(
    layout: DockLayout,
    state: tauri::State<Mutex<PersistedState>>,
    data_dir: tauri::State<PathBuf>,
) -> Result<(), String> {
    let mut persisted = recover_lock(state.inner());
    persisted.layout = layout.normalize();
    crate::state::save(data_dir.inner(), &persisted)
}
