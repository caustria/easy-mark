pub mod commands;
pub mod documents;
pub mod git;
pub mod models;
pub mod search;
pub mod state;
pub mod watcher;
pub mod workspace;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;

fn probe_writable_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path)
        .map_err(|error| format!("Could not create data folder {}: {error}", path.display()))?;
    let probe = path.join(".easy-mark-write-probe");
    let mut file = fs::File::create(&probe)
        .map_err(|error| format!("Could not create data-folder probe: {error}"))?;
    file.write_all(b"probe")
        .map_err(|error| format!("Could not write data-folder probe: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("Could not sync data-folder probe: {error}"))?;
    fs::remove_file(&probe).map_err(|error| format!("Could not remove data-folder probe: {error}"))
}

fn app_data_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path().app_data_dir().unwrap_or_else(|error| {
        eprintln!("Could not resolve Easy Mark application data folder: {error}");
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".easy-mark-data")
    })
}

fn resolve_data_dir(app: &tauri::AppHandle) -> PathBuf {
    let path = app_data_dir(app);
    if let Err(error) = probe_writable_dir(&path) {
        eprintln!("Easy Mark data-folder write probe failed: {error}");
    }
    path
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = resolve_data_dir(app.handle());
            let loaded = state::load(&data_dir);
            app.manage(Mutex::new(loaded.state));
            app.manage(loaded.recovered);
            app.manage(Mutex::new(workspace::WorkspaceRegistry::default()));
            app.manage(Mutex::new(watcher::WatcherManager::default()));
            app.manage(Mutex::new(search::SearchManager::default()));
            app.manage(data_dir);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::workspace::register_workspace_root,
            commands::workspace::inspect_dropped_path,
            commands::workspace::close_workspace,
            commands::workspace::forget_recent_workspace,
            commands::workspace::get_workspace_ui_state,
            commands::workspace::save_workspace_ui_state,
            commands::workspace::list_directory,
            commands::workspace::create_workspace_entry,
            commands::workspace::rename_workspace_entry,
            commands::workspace::move_workspace_entry,
            commands::workspace::delete_workspace_entry,
            commands::workspace::duplicate_workspace_entry,
            commands::workspace::reveal_workspace_entry,
            commands::document::read_document,
            commands::document::read_document_as_text,
            commands::document::read_workspace_asset,
            commands::document::read_preview_image,
            commands::document::open_document_external,
            commands::document::write_document,
            commands::git::git_status,
            commands::git::git_stage,
            commands::git::git_unstage,
            commands::git::git_commit,
            commands::git::git_discard,
            commands::git::git_init,
            commands::git::git_checkout_branch,
            commands::git::git_fetch,
            commands::git::git_pull,
            commands::git::git_push,
            commands::git::git_diff,
            commands::git::git_file_versions,
            commands::settings::get_app_state,
            commands::settings::update_settings,
            commands::settings::update_layout,
            commands::search::search_workspace,
            commands::search::cancel_workspace_search,
            commands::watcher::start_watcher,
            commands::watcher::stop_watcher,
            commands::watcher::rescan_workspace,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Easy Mark");
}
