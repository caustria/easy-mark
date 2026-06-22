use std::sync::Mutex;

use crate::git::{GitCliProvider, GitProvider};
use crate::models::{GitFileVersions, GitOperationResult, GitStatusResponse};
use crate::state::recover_lock;
use crate::workspace::WorkspaceRegistry;

fn root_path(
    root_id: &str,
    registry: &tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<std::path::PathBuf, String> {
    recover_lock(registry.inner()).root_owned(root_id)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn git_status(
    root_id: String,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<GitStatusResponse, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || GitCliProvider.status(&root_id, &root))
        .await
        .map_err(|error| format!("Git status task failed: {error}"))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn git_stage(
    root_id: String,
    relative_paths: Vec<String>,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<GitOperationResult, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || {
        GitCliProvider.stage(&root_id, &root, &relative_paths)
    })
    .await
    .map_err(|error| format!("Git stage task failed: {error}"))?
}

#[tauri::command(rename_all = "camelCase")]
pub async fn git_unstage(
    root_id: String,
    relative_paths: Vec<String>,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<GitOperationResult, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || {
        GitCliProvider.unstage(&root_id, &root, &relative_paths)
    })
    .await
    .map_err(|error| format!("Git unstage task failed: {error}"))?
}

#[tauri::command(rename_all = "camelCase")]
pub async fn git_commit(
    root_id: String,
    message: String,
    amend: bool,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<GitOperationResult, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || {
        GitCliProvider.commit(&root_id, &root, &message, amend)
    })
    .await
    .map_err(|error| format!("Git commit task failed: {error}"))?
}

#[tauri::command(rename_all = "camelCase")]
pub async fn git_discard(
    root_id: String,
    relative_paths: Vec<String>,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<GitOperationResult, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || {
        GitCliProvider.discard(&root_id, &root, &relative_paths)
    })
    .await
    .map_err(|error| format!("Git discard task failed: {error}"))?
}

#[tauri::command(rename_all = "camelCase")]
pub async fn git_init(
    root_id: String,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<GitOperationResult, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || GitCliProvider.init(&root_id, &root))
        .await
        .map_err(|error| format!("Git init task failed: {error}"))?
}

#[tauri::command(rename_all = "camelCase")]
pub async fn git_checkout_branch(
    root_id: String,
    branch: String,
    create: bool,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<GitOperationResult, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || {
        GitCliProvider.checkout_branch(&root_id, &root, &branch, create)
    })
    .await
    .map_err(|error| format!("Git branch task failed: {error}"))?
}

macro_rules! remote_command {
    ($name:ident, $method:ident, $label:literal) => {
        #[tauri::command(rename_all = "camelCase")]
        pub async fn $name(
            root_id: String,
            registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
        ) -> Result<GitOperationResult, String> {
            let root = root_path(&root_id, &registry)?;
            tauri::async_runtime::spawn_blocking(move || GitCliProvider.$method(&root_id, &root))
                .await
                .map_err(|error| format!("{} task failed: {}", $label, error))?
        }
    };
}

remote_command!(git_fetch, fetch, "Git fetch");
remote_command!(git_pull, pull, "Git pull");
remote_command!(git_push, push, "Git push");

#[tauri::command(rename_all = "camelCase")]
pub async fn git_diff(
    root_id: String,
    relative_path: String,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<String, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || {
        GitCliProvider.diff(&root_id, &root, &relative_path)
    })
    .await
    .map_err(|error| format!("Git diff task failed: {error}"))?
}

#[tauri::command(rename_all = "camelCase")]
pub async fn git_file_versions(
    root_id: String,
    relative_path: String,
    head_relative_path: Option<String>,
    registry: tauri::State<'_, Mutex<WorkspaceRegistry>>,
) -> Result<GitFileVersions, String> {
    let root = root_path(&root_id, &registry)?;
    tauri::async_runtime::spawn_blocking(move || {
        GitCliProvider.file_versions(
            &root_id,
            &root,
            &relative_path,
            head_relative_path.as_deref(),
        )
    })
    .await
    .map_err(|error| format!("Git comparison task failed: {error}"))?
}
