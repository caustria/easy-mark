use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::documents::{classify, decode, looks_binary};
use crate::models::{
    DocumentFormat, WorkspaceSearchMatch, WorkspaceSearchPage, WorkspaceSearchRequest,
};

const MAX_SEARCH_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_RESULTS_PER_PAGE: usize = 500;
const MAX_FILES_PER_REQUEST: usize = 50_000;
const MAX_TOTAL_READ_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Default)]
pub struct SearchManager {
    requests: HashMap<String, Arc<AtomicBool>>,
}

impl SearchManager {
    pub fn begin(&mut self, request_id: &str) -> Arc<AtomicBool> {
        let cancelled = Arc::new(AtomicBool::new(false));
        self.requests
            .insert(request_id.to_string(), cancelled.clone());
        cancelled
    }

    pub fn cancel(&mut self, request_id: &str) {
        if let Some(cancelled) = self.requests.get(request_id) {
            cancelled.store(true, Ordering::Relaxed);
        }
    }

    pub fn finish(&mut self, request_id: &str) {
        self.requests.remove(request_id);
    }
}

pub fn search(
    root: &Path,
    request: &WorkspaceSearchRequest,
    cancelled: &AtomicBool,
) -> Result<WorkspaceSearchPage, String> {
    let query = request.query.trim();
    if query.is_empty() {
        return Ok(WorkspaceSearchPage {
            request_id: request.request_id.clone(),
            results: Vec::new(),
            next_cursor: None,
            truncated: false,
        });
    }

    let mut files = Vec::new();
    collect_files(root, root, request, cancelled, &mut files)?;
    files.sort_by_key(|path| relative(root, path).to_lowercase());

    let limit = request.limit.clamp(1, MAX_RESULTS_PER_PAGE);
    let mut results = Vec::new();
    let skip = request.cursor;
    let mut seen = 0_usize;
    let mut read_bytes = 0_u64;
    let query_lower = query.to_lowercase();
    let mut has_more = false;

    'files: for path in &files {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let relative_path = relative(root, path);
        if request.filenames_only {
            if relative_path.to_lowercase().contains(&query_lower) {
                if seen >= skip {
                    if results.len() >= limit {
                        has_more = true;
                        break;
                    }
                    results.push(WorkspaceSearchMatch {
                        relative_path: relative_path.clone(),
                        line: 1,
                        column: 1,
                        offset: 0,
                        preview: relative_path,
                    });
                }
                seen += 1;
            }
            continue;
        }

        let size = path.metadata().map(|metadata| metadata.len()).unwrap_or(0);
        if size > MAX_SEARCH_FILE_BYTES || read_bytes.saturating_add(size) > MAX_TOTAL_READ_BYTES {
            continue;
        }
        let raw = match std::fs::read(path) {
            Ok(raw) => raw,
            Err(_) => continue,
        };
        read_bytes = read_bytes.saturating_add(raw.len() as u64);
        if looks_binary(&raw) {
            continue;
        }
        let text = decode(&raw).text;
        for (line_index, line) in text.lines().enumerate() {
            let line_lower = line.to_lowercase();
            let mut from = 0;
            while let Some(found) = line_lower[from..].find(&query_lower) {
                let column = from + found;
                if seen >= skip && results.len() >= limit {
                    has_more = true;
                    break 'files;
                }
                let line_start = text
                    .lines()
                    .take(line_index)
                    .map(|entry| entry.len() + 1)
                    .sum::<usize>();
                if seen >= skip {
                    results.push(WorkspaceSearchMatch {
                        relative_path: relative_path.clone(),
                        line: line_index + 1,
                        column: column + 1,
                        offset: line_start + column,
                        preview: line.trim().chars().take(240).collect(),
                    });
                }
                seen += 1;
                from = column + query_lower.len().max(1);
            }
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
        }
    }

    Ok(WorkspaceSearchPage {
        request_id: request.request_id.clone(),
        results,
        next_cursor: has_more.then_some(skip + limit),
        truncated: files.len() >= MAX_FILES_PER_REQUEST || read_bytes >= MAX_TOTAL_READ_BYTES,
    })
}

fn collect_files(
    root: &Path,
    directory: &Path,
    request: &WorkspaceSearchRequest,
    cancelled: &AtomicBool,
    files: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if cancelled.load(Ordering::Relaxed) || files.len() >= MAX_FILES_PER_REQUEST {
        return Ok(());
    }
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("Could not search {}: {error}", directory.display()))?;
    for entry in entries {
        if cancelled.load(Ordering::Relaxed) || files.len() >= MAX_FILES_PER_REQUEST {
            break;
        }
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() {
            let Ok(target) = path.canonicalize() else {
                continue;
            };
            if !target.starts_with(root) {
                continue;
            }
        }
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        let hidden = name.starts_with('.');
        if hidden && !request.include_hidden {
            continue;
        }
        if metadata.is_dir() {
            if is_heavy_folder(&name)
                || (request.respect_ignored && is_gitignored(root, &path, true))
            {
                continue;
            }
            collect_files(root, &path, request, cancelled, files)?;
        } else if metadata.is_file()
            && (!request.respect_ignored || !is_gitignored(root, &path, false))
            && (request.all_text_files || classify(&path) != DocumentFormat::Unsupported)
        {
            files.push(path);
        }
    }
    Ok(())
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn is_heavy_folder(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        ".git" | "node_modules" | "target" | "dist" | "build" | "vendor" | "__pycache__"
    )
}

fn is_gitignored(root: &Path, path: &Path, is_folder: bool) -> bool {
    let Ok(content) = std::fs::read_to_string(root.join(".gitignore")) else {
        return false;
    };
    let relative = relative(root, path);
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
        relative == pattern
            || relative.starts_with(&format!("{pattern}/"))
            || (!pattern.contains('/')
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy() == pattern))
    })
}

#[cfg(test)]
mod tests {
    use super::search;
    use crate::models::WorkspaceSearchRequest;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn searches_supported_files_and_pages_results() {
        let root = std::env::temp_dir().join(format!("easy-mark-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("nested")).unwrap();
        std::fs::write(root.join("a.md"), "needle one\nneedle two").unwrap();
        std::fs::write(root.join("nested").join("b.txt"), "needle three").unwrap();
        std::fs::write(root.join("skip.bin"), b"needle\0binary").unwrap();
        let request = WorkspaceSearchRequest {
            request_id: "test".into(),
            root_id: "root".into(),
            query: "needle".into(),
            all_text_files: false,
            include_hidden: false,
            respect_ignored: true,
            cursor: 0,
            limit: 2,
            filenames_only: false,
        };
        let first = search(&root, &request, &AtomicBool::new(false)).unwrap();
        assert_eq!(first.results.len(), 2);
        assert!(first.next_cursor.is_some());
        let _ = std::fs::remove_dir_all(root);
    }
}
