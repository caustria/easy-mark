use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use notify::event::{ModifyKind, RenameMode};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tauri::{AppHandle, Emitter};

use crate::models::{FilesystemEvent, FilesystemEventKind};

pub struct WatchRegistration {
    pub watcher: RecommendedWatcher,
    stop: Sender<()>,
}

#[derive(Default)]
pub struct WatcherManager {
    registrations: HashMap<String, WatchRegistration>,
}

impl WatcherManager {
    pub fn start(&mut self, app: AppHandle, root_id: String, root: PathBuf) -> Result<(), String> {
        self.stop(&root_id);
        let (event_tx, event_rx) = mpsc::channel::<notify::Result<Event>>();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let mut watcher = notify::recommended_watcher(move |event| {
            let _ = event_tx.send(event);
        })
        .map_err(|error| format!("Could not create workspace watcher: {error}"))?;
        watcher
            .watch(&root, RecursiveMode::Recursive)
            .map_err(|error| format!("Could not watch {}: {error}", root.display()))?;

        let thread_root_id = root_id.clone();
        std::thread::Builder::new()
            .name(format!("easy-mark-watcher-{root_id}"))
            .spawn(move || loop {
                if stop_rx.try_recv().is_ok() {
                    break;
                }
                let first = match event_rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(event) => event,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                let mut batch = vec![first];
                while let Ok(event) = event_rx.recv_timeout(Duration::from_millis(120)) {
                    batch.push(event);
                    if batch.len() >= 2048 {
                        break;
                    }
                }
                for error in batch.iter().filter_map(|result| result.as_ref().err()) {
                    let _ = app.emit(
                        "workspace-watcher-error",
                        format!("Watcher error for {}: {error}", root.display()),
                    );
                }
                let normalized = normalize_batch(&thread_root_id, &root, batch);
                if normalized.is_empty() {
                    continue;
                }
                for event in normalized {
                    let _ = app.emit("workspace-fs-event", event);
                }
            })
            .map_err(|error| format!("Could not start watcher worker: {error}"))?;

        self.registrations.insert(
            root_id,
            WatchRegistration {
                watcher,
                stop: stop_tx,
            },
        );
        Ok(())
    }

    pub fn stop(&mut self, root_id: &str) {
        if let Some(registration) = self.registrations.remove(root_id) {
            let _ = registration.stop.send(());
            drop(registration.watcher);
        }
    }

    pub fn stop_all(&mut self) {
        for (_, registration) in self.registrations.drain() {
            let _ = registration.stop.send(());
            drop(registration.watcher);
        }
    }
}

impl Drop for WatcherManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn normalize_batch(
    root_id: &str,
    root: &Path,
    batch: Vec<notify::Result<Event>>,
) -> Vec<FilesystemEvent> {
    let mut output = Vec::new();
    let mut seen = HashSet::new();
    let mut rename_from: Vec<PathBuf> = Vec::new();
    let mut rename_to: Vec<PathBuf> = Vec::new();
    for result in batch {
        let Ok(event) = result else {
            continue;
        };
        if matches!(
            event.kind,
            EventKind::Modify(ModifyKind::Name(RenameMode::Both))
        ) && event.paths.len() >= 2
        {
            if is_temporary_path(&event.paths[0]) && !is_temporary_path(&event.paths[1]) {
                if let Some(current) = relative_path(root, &event.paths[1]) {
                    push_event(
                        &mut output,
                        &mut seen,
                        root_id,
                        FilesystemEventKind::Modify,
                        current,
                        None,
                        event.paths.get(1),
                    );
                }
                continue;
            }
            let previous = relative_path(root, &event.paths[0]);
            let current = relative_path(root, &event.paths[1]);
            if let (Some(previous), Some(current)) = (previous, current) {
                push_event(
                    &mut output,
                    &mut seen,
                    root_id,
                    FilesystemEventKind::Rename,
                    current,
                    Some(previous),
                    event.paths.get(1),
                );
            }
            continue;
        }
        if matches!(
            event.kind,
            EventKind::Modify(ModifyKind::Name(RenameMode::From))
        ) {
            rename_from.extend(event.paths);
            continue;
        }
        if matches!(
            event.kind,
            EventKind::Modify(ModifyKind::Name(RenameMode::To))
        ) {
            rename_to.extend(event.paths);
            continue;
        }
        if event.paths.iter().any(|path| is_temporary_path(path)) {
            continue;
        }
        let kind = match event.kind {
            EventKind::Create(_) => FilesystemEventKind::Create,
            EventKind::Remove(_) => FilesystemEventKind::Remove,
            EventKind::Modify(ModifyKind::Name(_)) => FilesystemEventKind::Rename,
            EventKind::Modify(_) => FilesystemEventKind::Modify,
            _ => continue,
        };
        for path in &event.paths {
            let Some(relative) = relative_path(root, path) else {
                continue;
            };
            push_event(
                &mut output,
                &mut seen,
                root_id,
                kind,
                relative,
                None,
                Some(path),
            );
        }
    }
    for (from, to) in rename_from.into_iter().zip(rename_to) {
        if is_temporary_path(&from) && !is_temporary_path(&to) {
            if let Some(current) = relative_path(root, &to) {
                push_event(
                    &mut output,
                    &mut seen,
                    root_id,
                    FilesystemEventKind::Modify,
                    current,
                    None,
                    Some(&to),
                );
            }
        } else if let (Some(previous), Some(current)) =
            (relative_path(root, &from), relative_path(root, &to))
        {
            push_event(
                &mut output,
                &mut seen,
                root_id,
                FilesystemEventKind::Rename,
                current,
                Some(previous),
                Some(&to),
            );
        }
    }
    output
}

fn push_event(
    output: &mut Vec<FilesystemEvent>,
    seen: &mut HashSet<String>,
    root_id: &str,
    kind: FilesystemEventKind,
    relative_path: String,
    previous_relative_path: Option<String>,
    path: Option<&PathBuf>,
) {
    let key = format!("{kind:?}:{relative_path}:{previous_relative_path:?}");
    if !seen.insert(key) {
        return;
    }
    let revision = path.and_then(|path| {
        path.is_file()
            .then(|| {
                std::fs::read(path)
                    .ok()
                    .map(|bytes| revision_for(path, &bytes))
            })
            .flatten()
    });
    let observed_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    output.push(FilesystemEvent {
        event_id: format!("event-{observed_at_ms}-{}", output.len()),
        root_id: root_id.to_string(),
        kind,
        relative_path,
        previous_relative_path,
        revision,
        observed_at_ms,
    });
}

fn revision_for(path: &Path, bytes: &[u8]) -> String {
    let modified = path
        .metadata()
        .ok()
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("v1-{}-{modified}-{hash:016x}", bytes.len())
}

fn relative_path(root: &Path, path: &Path) -> Option<String> {
    if path.exists() {
        let canonical_root = root.canonicalize().ok()?;
        let canonical_path = path.canonicalize().ok()?;
        if !canonical_path.starts_with(canonical_root) {
            return None;
        }
    }
    let relative = path.strip_prefix(root).ok()?;
    let normalized = relative.to_string_lossy().replace('\\', "/");
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

fn is_temporary_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.contains(".easy-mark-tmp-"))
}

#[cfg(test)]
mod tests {
    use super::{normalize_batch, relative_path};
    use notify::event::{ModifyKind, RenameMode};
    use notify::{Event, EventKind};
    use std::path::Path;

    #[test]
    fn paths_are_workspace_relative() {
        assert_eq!(
            relative_path(Path::new("C:/work"), Path::new("C:/work/docs/readme.md")),
            Some("docs/readme.md".into())
        );
    }

    #[test]
    fn event_bursts_are_deduplicated() {
        let root = std::env::temp_dir().join("easy-mark-watcher-normalize");
        let path = root.join("note.md");
        let events = vec![
            Ok(Event::new(EventKind::Any).add_path(path.clone())),
            Ok(Event::new(EventKind::Any).add_path(path)),
        ];
        assert!(normalize_batch("root", &root, events).is_empty());
    }

    #[test]
    fn atomic_temp_rename_becomes_a_single_modify() {
        let root = std::env::temp_dir().join("easy-mark-watcher-atomic");
        std::fs::create_dir_all(&root).unwrap();
        let temporary = root.join("note.md.easy-mark-tmp-1");
        let final_path = root.join("note.md");
        std::fs::write(&final_path, "done").unwrap();
        let event = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)))
            .add_path(temporary)
            .add_path(final_path);
        let normalized = normalize_batch("root", &root, vec![Ok(event)]);
        assert_eq!(normalized.len(), 1);
        assert!(matches!(
            normalized[0].kind,
            crate::models::FilesystemEventKind::Modify
        ));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn large_modify_bursts_coalesce_to_one_path_event() {
        let root = std::env::temp_dir().join("easy-mark-watcher-burst");
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("note.md");
        std::fs::write(&path, "final").unwrap();
        let events = (0..5000)
            .map(|_| Ok(Event::new(EventKind::Modify(ModifyKind::Any)).add_path(path.clone())))
            .collect();
        let normalized = normalize_batch("root", &root, events);
        assert_eq!(normalized.len(), 1);
        assert!(normalized[0]
            .revision
            .as_deref()
            .is_some_and(|revision| revision.starts_with("v1-5-")));
        let _ = std::fs::remove_dir_all(root);
    }
}
