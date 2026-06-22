use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::models::{
    DroppedPath, DroppedPathKind, NodeKind, PersistedState, TreeNode, Workspace, WorkspaceUiState,
    MAX_RECENT_WORKSPACES, MAX_WORKSPACE_STATES,
};

#[tauri::command(rename_all = "camelCase")]
pub fn inspect_dropped_path(
    path: String,
    root_id: Option<String>,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<DroppedPath, String> {
    let canonical = PathBuf::from(&path)
        .canonicalize()
        .map_err(|error| format!("Could not access dropped path: {error}"))?;
    if canonical.is_dir() {
        return Ok(DroppedPath {
            kind: DroppedPathKind::Folder,
            workspace_path: canonical.display().to_string(),
            relative_path: None,
        });
    }
    if !canonical.is_file() || !crate::documents::classify(&canonical).is_supported() {
        return Err("Only Markdown, MDX, HTML, and text files can be opened".into());
    }

    let registry = recover_lock(registry.inner());
    if let Some(root_id) = root_id {
        if let Ok(root) = registry.root(&root_id) {
            if let Ok(relative) = canonical.strip_prefix(root) {
                return Ok(DroppedPath {
                    kind: DroppedPathKind::Document,
                    workspace_path: root.display().to_string(),
                    relative_path: Some(relative.to_string_lossy().replace('\\', "/")),
                });
            }
        }
    }
    let parent = canonical
        .parent()
        .ok_or_else(|| "Dropped document has no containing folder".to_string())?;
    Ok(DroppedPath {
        kind: DroppedPathKind::Document,
        workspace_path: parent.display().to_string(),
        relative_path: canonical
            .file_name()
            .map(|name| name.to_string_lossy().into_owned()),
    })
}
use crate::state::recover_lock;
use crate::watcher::WatcherManager;
use crate::workspace::WorkspaceRegistry;

#[tauri::command]
pub fn register_workspace_root(
    path: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
    state: tauri::State<Mutex<PersistedState>>,
    data_dir: tauri::State<PathBuf>,
) -> Result<Workspace, String> {
    let workspace = recover_lock(registry.inner()).register(PathBuf::from(&path).as_path())?;
    let canonical = workspace.roots[0].path.clone();

    let mut persisted = recover_lock(state.inner());
    persisted
        .recent_workspaces
        .retain(|entry| entry != &canonical);
    persisted.recent_workspaces.insert(0, canonical.clone());
    persisted.recent_workspaces.truncate(MAX_RECENT_WORKSPACES);
    persisted.last_workspace = Some(canonical);
    crate::state::save(data_dir.inner(), &persisted)?;
    Ok(workspace)
}

#[tauri::command]
pub fn close_workspace(
    root_id: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
    watchers: tauri::State<Mutex<WatcherManager>>,
    state: tauri::State<Mutex<PersistedState>>,
    data_dir: tauri::State<PathBuf>,
) -> Result<(), String> {
    recover_lock(watchers.inner()).stop(&root_id);
    recover_lock(registry.inner()).unregister(&root_id);
    let mut persisted = recover_lock(state.inner());
    persisted.last_workspace = None;
    crate::state::save(data_dir.inner(), &persisted)
}

#[tauri::command]
pub fn forget_recent_workspace(
    path: String,
    state: tauri::State<Mutex<PersistedState>>,
    data_dir: tauri::State<PathBuf>,
) -> Result<(), String> {
    let mut persisted = recover_lock(state.inner());
    persisted.recent_workspaces.retain(|entry| entry != &path);
    if persisted.last_workspace.as_deref() == Some(path.as_str()) {
        persisted.last_workspace = None;
    }
    crate::state::save(data_dir.inner(), &persisted)
}

#[tauri::command(rename_all = "camelCase")]
pub fn get_workspace_ui_state(
    root_id: String,
    state: tauri::State<Mutex<PersistedState>>,
) -> WorkspaceUiState {
    recover_lock(state.inner())
        .workspace_states
        .get(&root_id)
        .cloned()
        .unwrap_or_default()
}

#[tauri::command(rename_all = "camelCase")]
pub fn save_workspace_ui_state(
    root_id: String,
    workspace_state: WorkspaceUiState,
    state: tauri::State<Mutex<PersistedState>>,
    data_dir: tauri::State<PathBuf>,
) -> Result<(), String> {
    let mut persisted = recover_lock(state.inner());
    persisted
        .workspace_states
        .insert(root_id.clone(), workspace_state.normalize());
    while persisted.workspace_states.len() > MAX_WORKSPACE_STATES {
        let Some(stale) = persisted
            .workspace_states
            .keys()
            .find(|candidate| *candidate != &root_id)
            .cloned()
        else {
            break;
        };
        persisted.workspace_states.remove(&stale);
    }
    crate::state::save(data_dir.inner(), &persisted)
}

#[tauri::command(rename_all = "camelCase")]
pub fn list_directory(
    root_id: String,
    relative_path: String,
    full_file_mode: bool,
    show_hidden_files: bool,
    respect_ignored_files: bool,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<Vec<TreeNode>, String> {
    let registry = recover_lock(registry.inner());
    list_directory_impl(
        &registry,
        &root_id,
        &relative_path,
        full_file_mode,
        show_hidden_files,
        respect_ignored_files,
    )
}

fn list_directory_impl(
    registry: &WorkspaceRegistry,
    root_id: &str,
    relative_path: &str,
    full_file_mode: bool,
    show_hidden_files: bool,
    respect_ignored_files: bool,
) -> Result<Vec<TreeNode>, String> {
    let directory = registry.resolve_existing(root_id, relative_path)?;
    if !directory.is_dir() {
        return Err("Requested path is not a folder".into());
    }
    let root = registry.root(root_id)?;
    let mut nodes = Vec::new();
    for entry in std::fs::read_dir(&directory)
        .map_err(|error| format!("Could not list {}: {error}", directory.display()))?
    {
        let entry = entry.map_err(|error| format!("Could not read folder entry: {error}"))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let metadata = std::fs::symlink_metadata(&path)
            .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;

        if metadata.file_type().is_symlink() {
            match path.canonicalize() {
                Ok(target) if target.starts_with(root) => {}
                _ => continue,
            }
        }

        let canonical_metadata = std::fs::metadata(&path)
            .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;
        let is_folder = canonical_metadata.is_dir();
        if (!show_hidden_files && name.starts_with('.'))
            || (is_folder && is_heavy_folder(&name))
            || (respect_ignored_files && is_gitignored(root, &path, is_folder))
        {
            continue;
        }
        let format = (!is_folder).then(|| crate::documents::classify(&path));
        if !full_file_mode
            && !is_folder
            && matches!(format, Some(crate::models::DocumentFormat::Unsupported))
        {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .map_err(|_| "Folder entry escaped the workspace root")?
            .to_string_lossy()
            .replace('\\', "/");
        let selectable =
            is_folder || !matches!(format, Some(crate::models::DocumentFormat::Unsupported));
        nodes.push(TreeNode {
            id: node_id(root_id, &relative, &canonical_metadata),
            root_id: root_id.to_string(),
            name,
            relative_path: relative,
            kind: if is_folder {
                NodeKind::Folder
            } else {
                NodeKind::File
            },
            format,
            selectable,
            // Folders are shown optimistically and removed by the client if expansion is empty.
            has_children: is_folder.then_some(true),
            children_loaded: is_folder.then_some(false),
            git_status: None,
        });
    }
    nodes.sort_by(compare_nodes);
    Ok(nodes)
}

fn is_heavy_folder(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "node_modules" | "target" | "dist" | "build" | "vendor" | "__pycache__"
    )
}

fn is_gitignored(root: &Path, path: &Path, is_folder: bool) -> bool {
    let Ok(content) = std::fs::read_to_string(root.join(".gitignore")) else {
        return false;
    };
    let relative = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    content.lines().any(|line| {
        let pattern = line.trim();
        if pattern.is_empty() || pattern.starts_with('#') || pattern.starts_with('!') {
            return false;
        }
        let directory_only = pattern.ends_with('/');
        if directory_only && !is_folder {
            return false;
        }
        let pattern = pattern.trim_matches('/');
        glob_matches(pattern, &relative)
            || (!pattern.contains('/')
                && glob_matches(
                    pattern,
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .as_ref(),
                ))
    })
}

fn glob_matches(pattern: &str, value: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == value || value.starts_with(&format!("{pattern}/"));
    }
    let mut remainder = value;
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if index == 0 && !pattern.starts_with('*') {
            let Some(next) = remainder.strip_prefix(part) else {
                return false;
            };
            remainder = next;
        } else if let Some(position) = remainder.find(part) {
            remainder = &remainder[position + part.len()..];
        } else {
            return false;
        }
    }
    pattern.ends_with('*') || remainder.is_empty() || remainder.starts_with('/')
}

fn compare_nodes(left: &TreeNode, right: &TreeNode) -> Ordering {
    let left_folder = matches!(left.kind, NodeKind::Folder);
    let right_folder = matches!(right.kind, NodeKind::Folder);
    right_folder
        .cmp(&left_folder)
        .then_with(|| natural_cmp(&left.name, &right.name))
        .then_with(|| left.name.cmp(&right.name))
}

fn natural_cmp(left: &str, right: &str) -> Ordering {
    let left = left.to_lowercase();
    let right = right.to_lowercase();
    let mut l = left.chars().peekable();
    let mut r = right.chars().peekable();
    loop {
        match (l.peek(), r.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                let ln: String = std::iter::from_fn(|| l.next_if(|c| c.is_ascii_digit())).collect();
                let rn: String = std::iter::from_fn(|| r.next_if(|c| c.is_ascii_digit())).collect();
                let trimmed_l = ln.trim_start_matches('0');
                let trimmed_r = rn.trim_start_matches('0');
                let order = trimmed_l
                    .len()
                    .cmp(&trimmed_r.len())
                    .then_with(|| trimmed_l.cmp(trimmed_r))
                    .then_with(|| ln.len().cmp(&rn.len()));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(_), Some(_)) => {
                let order = l.next().cmp(&r.next());
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

#[tauri::command(rename_all = "camelCase")]
pub fn create_workspace_entry(
    root_id: String,
    parent_relative_path: String,
    name: String,
    folder: bool,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<(), String> {
    let path =
        recover_lock(registry.inner()).resolve_new_child(&root_id, &parent_relative_path, &name)?;
    if path.exists() {
        return Err("An entry with that name already exists".into());
    }
    if folder {
        std::fs::create_dir(&path)
    } else {
        std::fs::File::create(&path).map(|_| ())
    }
    .map_err(|error| format!("Could not create {}: {error}", path.display()))
}

#[tauri::command(rename_all = "camelCase")]
pub fn rename_workspace_entry(
    root_id: String,
    relative_path: String,
    new_name: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<(), String> {
    require_entry_path(&relative_path)?;
    let registry = recover_lock(registry.inner());
    let source = registry.resolve_existing(&root_id, &relative_path)?;
    let parent_relative = parent_relative_path(&relative_path);
    let destination = registry.resolve_new_child(&root_id, &parent_relative, &new_name)?;
    if destination.exists() {
        return Err("An entry with that name already exists".into());
    }
    std::fs::rename(&source, &destination)
        .map_err(|error| format!("Could not rename {}: {error}", source.display()))
}

#[tauri::command(rename_all = "camelCase")]
pub fn move_workspace_entry(
    root_id: String,
    relative_path: String,
    destination_folder: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<(), String> {
    require_entry_path(&relative_path)?;
    let registry = recover_lock(registry.inner());
    let source = registry.resolve_existing(&root_id, &relative_path)?;
    let name = source
        .file_name()
        .ok_or("Entry has no name")?
        .to_string_lossy();
    let destination = registry.resolve_new_child(&root_id, &destination_folder, &name)?;
    if source.is_dir() && destination.starts_with(&source) {
        return Err("A folder cannot be moved inside itself".into());
    }
    if destination.exists() {
        return Err("The destination already contains an entry with that name".into());
    }
    std::fs::rename(&source, &destination)
        .map_err(|error| format!("Could not move {}: {error}", source.display()))
}

#[tauri::command(rename_all = "camelCase")]
pub fn delete_workspace_entry(
    root_id: String,
    relative_path: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<(), String> {
    require_entry_path(&relative_path)?;
    let path = recover_lock(registry.inner()).resolve_existing(&root_id, &relative_path)?;
    trash::delete(&path).map_err(|error| {
        format!(
            "Could not move {} to the recycle bin/trash: {error}",
            path.display()
        )
    })
}

#[tauri::command(rename_all = "camelCase")]
pub fn duplicate_workspace_entry(
    root_id: String,
    relative_path: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<(), String> {
    require_entry_path(&relative_path)?;
    let registry = recover_lock(registry.inner());
    let source = registry.resolve_existing(&root_id, &relative_path)?;
    let destination = duplicate_path(&source);
    if source.is_dir() {
        copy_directory(&source, &destination)
    } else {
        std::fs::copy(&source, &destination)
            .map(|_| ())
            .map_err(|error| format!("Could not duplicate {}: {error}", source.display()))
    }
}

fn copy_directory(source: &Path, destination: &Path) -> Result<(), String> {
    std::fs::create_dir(destination)
        .map_err(|error| format!("Could not create {}: {error}", destination.display()))?;
    for entry in std::fs::read_dir(source)
        .map_err(|error| format!("Could not read {}: {error}", source.display()))?
    {
        let entry = entry.map_err(|error| format!("Could not read folder entry: {error}"))?;
        let metadata = entry
            .file_type()
            .map_err(|error| format!("Could not inspect {}: {error}", entry.path().display()))?;
        if metadata.is_symlink() {
            return Err("Folder duplication does not follow symbolic links".into());
        }
        let target = destination.join(entry.file_name());
        if metadata.is_dir() {
            copy_directory(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)
                .map_err(|error| format!("Could not copy {}: {error}", entry.path().display()))?;
        }
    }
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn reveal_workspace_entry(
    root_id: String,
    relative_path: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<(), String> {
    let path = recover_lock(registry.inner()).resolve_existing(&root_id, &relative_path)?;
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open")
        .arg("-R")
        .arg(&path)
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open")
        .arg(path.parent().unwrap_or(&path))
        .spawn();
    result
        .map(|_| ())
        .map_err(|error| format!("Could not reveal {}: {error}", path.display()))
}

fn duplicate_path(source: &Path) -> PathBuf {
    let parent = source.parent().unwrap_or_else(|| Path::new(""));
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let extension = source.extension().map(|value| value.to_string_lossy());
    for index in 1.. {
        let suffix = if index == 1 {
            " copy".to_string()
        } else {
            format!(" copy {index}")
        };
        let name = match &extension {
            Some(extension) => format!("{stem}{suffix}.{extension}"),
            None => format!("{stem}{suffix}"),
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!()
}

fn parent_relative_path(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(|value| value.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

fn require_entry_path(relative_path: &str) -> Result<(), String> {
    if relative_path.trim_matches(['/', '\\']).is_empty() {
        Err("The workspace root cannot be renamed, moved, deleted, or duplicated".into())
    } else {
        Ok(())
    }
}

#[allow(unreachable_code)]
fn node_id(root_id: &str, relative_path: &str, metadata: &std::fs::Metadata) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        return format!("{root_id}:fs:{}:{}", metadata.dev(), metadata.ino());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let creation_time = metadata.creation_time();
        if creation_time != 0 {
            return format!("{root_id}:fs:windows-{creation_time:016x}");
        }
    }
    format!(
        "{root_id}:path:{}",
        stable_hash(path_comparison_key(relative_path).as_bytes())
    )
}

fn path_comparison_key(relative_path: &str) -> String {
    let normalized = relative_path.replace('\\', "/");
    if cfg!(windows) {
        normalized.to_lowercase()
    } else {
        normalized
    }
}

fn stable_hash(bytes: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::{
        list_directory_impl, natural_cmp, node_id, path_comparison_key, require_entry_path,
        stable_hash,
    };
    use crate::workspace::WorkspaceRegistry;
    use std::cmp::Ordering;
    use std::fs;

    #[test]
    fn natural_sort_orders_numbers_by_value() {
        assert_eq!(natural_cmp("file2.md", "file10.md"), Ordering::Less);
        assert_eq!(natural_cmp("File2.md", "file2.md"), Ordering::Equal);
    }

    #[test]
    fn path_keys_use_forward_slashes() {
        assert_eq!(path_comparison_key("docs\\guide.md"), "docs/guide.md");
    }

    #[test]
    fn stable_hash_is_repeatable() {
        assert_eq!(stable_hash(b"same"), stable_hash(b"same"));
        assert_ne!(stable_hash(b"same"), stable_hash(b"different"));
    }

    #[test]
    fn node_identity_survives_rename_when_platform_metadata_supports_it() {
        let directory =
            std::env::temp_dir().join(format!("easy-mark-node-id-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let before = directory.join("before.md");
        let after = directory.join("after.md");
        fs::write(&before, "content").unwrap();
        let before_id = node_id("root", "before.md", &fs::metadata(&before).unwrap());
        fs::rename(&before, &after).unwrap();
        let after_id = node_id("root", "after.md", &fs::metadata(&after).unwrap());
        assert_eq!(before_id, after_id);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn directory_listing_is_immediate_natural_and_mode_aware() {
        let directory =
            std::env::temp_dir().join(format!("easy-mark-list-directory-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(directory.join("nested")).unwrap();
        fs::create_dir_all(directory.join("node_modules")).unwrap();
        fs::write(directory.join("file10.md"), "10").unwrap();
        fs::write(directory.join("file2.md"), "2").unwrap();
        fs::write(directory.join("image.png"), "png").unwrap();
        fs::write(directory.join("nested").join("child.md"), "child").unwrap();

        let mut registry = WorkspaceRegistry::default();
        let workspace = registry.register(&directory).unwrap();
        let root_id = &workspace.roots[0].id;
        let document_nodes =
            list_directory_impl(&registry, root_id, "", false, false, true).unwrap();
        let names: Vec<&str> = document_nodes
            .iter()
            .map(|node| node.name.as_str())
            .collect();

        assert_eq!(names, vec!["nested", "file2.md", "file10.md"]);
        assert!(!names.contains(&"child.md"));
        assert!(!names.contains(&"node_modules"));
        assert!(!names.contains(&"image.png"));

        let full_nodes = list_directory_impl(&registry, root_id, "", true, true, false).unwrap();
        assert!(!full_nodes.iter().any(|node| node.name == "node_modules"));
        let image = full_nodes
            .iter()
            .find(|node| node.name == "image.png")
            .unwrap();
        assert!(!image.selectable);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn destructive_operations_reject_the_workspace_root() {
        assert!(require_entry_path("").is_err());
        assert!(require_entry_path("/").is_err());
        assert!(require_entry_path("notes.md").is_ok());
    }
}
