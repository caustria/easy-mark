use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};

use crate::models::{Workspace, WorkspaceRoot};

#[derive(Default)]
pub struct WorkspaceRegistry {
    roots: HashMap<String, PathBuf>,
}

impl WorkspaceRegistry {
    /// Symlink policy: links may be traversed only when their canonical target
    /// remains inside the same registered workspace root.
    pub fn register(&mut self, path: &Path) -> Result<Workspace, String> {
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("Could not open {}: {error}", path.display()))?;
        if !canonical.is_dir() {
            return Err(format!("{} is not a folder", canonical.display()));
        }

        let id = root_id(&canonical);
        let name = canonical
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| canonical.display().to_string());
        // Easy Mark v1 deliberately supports one workspace root at a time.
        self.roots.clear();
        self.roots.insert(id.clone(), canonical.clone());

        Ok(Workspace {
            id: format!("workspace-{id}"),
            name: name.clone(),
            roots: vec![WorkspaceRoot {
                id,
                name,
                path: canonical.display().to_string(),
            }],
        })
    }

    pub fn root(&self, root_id: &str) -> Result<&Path, String> {
        self.roots
            .get(root_id)
            .map(PathBuf::as_path)
            .ok_or_else(|| "Unknown workspace root".into())
    }

    pub fn root_owned(&self, root_id: &str) -> Result<PathBuf, String> {
        self.root(root_id).map(Path::to_path_buf)
    }

    pub fn unregister(&mut self, root_id: &str) {
        self.roots.remove(root_id);
    }

    pub fn resolve_existing(&self, root_id: &str, relative_path: &str) -> Result<PathBuf, String> {
        let root = self.root(root_id)?;
        let joined = join_relative(root, relative_path)?;
        let canonical = joined
            .canonicalize()
            .map_err(|error| format!("Could not access {}: {error}", joined.display()))?;
        ensure_contained(root, &canonical)?;
        Ok(canonical)
    }

    pub fn resolve_for_write(&self, root_id: &str, relative_path: &str) -> Result<PathBuf, String> {
        let root = self.root(root_id)?;
        let joined = join_relative(root, relative_path)?;
        let parent = joined
            .parent()
            .ok_or_else(|| "Document path has no parent".to_string())?
            .canonicalize()
            .map_err(|error| format!("Could not access document folder: {error}"))?;
        ensure_contained(root, &parent)?;
        Ok(joined)
    }

    pub fn resolve_new_child(
        &self,
        root_id: &str,
        parent_relative_path: &str,
        name: &str,
    ) -> Result<PathBuf, String> {
        validate_name(name)?;
        let parent = self.resolve_existing(root_id, parent_relative_path)?;
        if !parent.is_dir() {
            return Err("Parent path is not a folder".into());
        }
        let child = parent.join(name);
        ensure_contained(self.root(root_id)?, &parent)?;
        Ok(child)
    }
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err("Name must be a single non-empty file or folder name".into());
    }
    Ok(())
}

fn join_relative(root: &Path, relative_path: &str) -> Result<PathBuf, String> {
    let relative = Path::new(relative_path);
    if relative.is_absolute() {
        return Err("Absolute paths are not allowed".into());
    }

    for component in relative.components() {
        if !matches!(component, Component::Normal(_) | Component::CurDir) {
            return Err("Path traversal is not allowed".into());
        }
    }

    Ok(root.join(relative))
}

fn ensure_contained(root: &Path, candidate: &Path) -> Result<(), String> {
    if candidate.starts_with(root) {
        Ok(())
    } else {
        Err("Path escapes the workspace root".into())
    }
}

fn root_id(path: &Path) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let key = path.to_string_lossy();
    if cfg!(windows) {
        key.to_lowercase().hash(&mut hasher);
    } else {
        key.hash(&mut hasher);
    }
    format!("root-{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::{join_relative, WorkspaceRegistry};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture_path(label: &str) -> std::path::PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("easy-mark-{label}-{}-{nonce}", std::process::id()))
    }

    #[test]
    fn rejects_parent_and_absolute_paths() {
        let root = std::env::temp_dir();
        assert!(join_relative(&root, "../escape.md").is_err());
        assert!(join_relative(&root, &root.display().to_string()).is_err());
    }

    #[test]
    fn registers_a_folder_and_resolves_a_child() {
        let fixture = fixture_path("workspace-test");
        let _ = fs::remove_dir_all(&fixture);
        fs::create_dir_all(&fixture).unwrap();
        fs::write(fixture.join("note.md"), "# Note").unwrap();

        let mut registry = WorkspaceRegistry::default();
        let workspace = registry.register(&fixture).unwrap();
        let root_id = &workspace.roots[0].id;
        let resolved = registry.resolve_existing(root_id, "note.md").unwrap();

        assert_eq!(resolved, fixture.join("note.md").canonicalize().unwrap());
        fs::remove_dir_all(fixture).unwrap();
    }

    #[test]
    fn rejects_symlinks_that_escape_the_registered_root() {
        let fixture = fixture_path("symlink-root");
        let outside = fixture_path("symlink-outside");
        fs::create_dir_all(&fixture).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.md"), "outside").unwrap();

        let link = fixture.join("escape");
        #[cfg(windows)]
        let link_result = std::os::windows::fs::symlink_dir(&outside, &link);
        #[cfg(unix)]
        let link_result = std::os::unix::fs::symlink(&outside, &link);

        if link_result.is_ok() {
            let mut registry = WorkspaceRegistry::default();
            let workspace = registry.register(&fixture).unwrap();
            assert!(registry
                .resolve_existing(&workspace.roots[0].id, "escape/secret.md")
                .is_err());
        }

        let _ = fs::remove_dir_all(&fixture);
        let _ = fs::remove_dir_all(&outside);
    }
}
