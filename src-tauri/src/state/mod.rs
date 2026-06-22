use crate::models::PersistedState;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_STATE_BYTES: u64 = 2 * 1024 * 1024;

pub struct LoadedState {
    pub state: PersistedState,
    pub recovered: bool,
}

pub fn recover_lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn load(app_data_dir: &Path) -> LoadedState {
    let path = app_data_dir.join("state.json");
    if path
        .metadata()
        .is_ok_and(|metadata| metadata.len() > MAX_STATE_BYTES)
    {
        return recover_corrupt_state(&path, "state file exceeds the 2 MiB limit");
    }
    match std::fs::read_to_string(&path) {
        Ok(content) => match serde_json::from_str(&content) {
            Ok(state) => LoadedState {
                state: PersistedState::normalize(state),
                recovered: false,
            },
            Err(error) => recover_corrupt_state(&path, &error.to_string()),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => LoadedState {
            state: PersistedState::default(),
            recovered: false,
        },
        Err(error) => {
            eprintln!("Could not read Easy Mark state {}: {error}", path.display());
            LoadedState {
                state: PersistedState::default(),
                recovered: false,
            }
        }
    }
}

pub fn save(app_data_dir: &Path, state: &PersistedState) -> Result<(), String> {
    std::fs::create_dir_all(app_data_dir)
        .map_err(|error| format!("Could not create application data folder: {error}"))?;
    let json = serde_json::to_vec_pretty(state)
        .map_err(|error| format!("Could not serialize application state: {error}"))?;
    if json.len() as u64 > MAX_STATE_BYTES {
        return Err("Application state exceeds the 2 MiB limit".into());
    }
    let path = app_data_dir.join("state.json");
    let temporary = app_data_dir.join(format!("state.json.tmp-{}", std::process::id()));

    let mut file = std::fs::File::create(&temporary)
        .map_err(|error| format!("Could not create temporary state file: {error}"))?;
    file.write_all(&json)
        .map_err(|error| format!("Could not write temporary state file: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("Could not sync temporary state file: {error}"))?;
    replace_file(&temporary, &path)
        .map_err(|error| format!("Could not replace application state: {error}"))
}

pub fn replace_file(temporary: &Path, destination: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };

        let source: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
        let target: Vec<u16> = destination
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        let flags = MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH;
        let result = unsafe { MoveFileExW(source.as_ptr(), target.as_ptr(), flags) };
        if result == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        std::fs::rename(temporary, destination)
    }
}

fn corrupt_state_path(path: &Path) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    path.with_file_name(format!("state.json.corrupt-{timestamp}"))
}

fn recover_corrupt_state(path: &Path, error: &str) -> LoadedState {
    let backup = corrupt_state_path(path);
    let _ = std::fs::rename(path, &backup);
    eprintln!(
        "Recovered from corrupt Easy Mark state {}; backup: {}: {error}",
        path.display(),
        backup.display()
    );
    LoadedState {
        state: PersistedState::default(),
        recovered: true,
    }
}

#[cfg(test)]
mod tests {
    use super::{load, save};
    use crate::models::PersistedState;
    use std::fs;

    fn fixture(label: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("easy-mark-state-{label}-{}", std::process::id()))
    }

    #[test]
    fn atomic_state_save_round_trips() {
        let directory = fixture("round-trip");
        let _ = fs::remove_dir_all(&directory);
        let mut state = PersistedState::default();
        state.recent_workspaces.push("C:/work/notes".into());
        save(&directory, &state).unwrap();
        let loaded = load(&directory);
        assert!(!loaded.recovered);
        assert_eq!(loaded.state.recent_workspaces, vec!["C:/work/notes"]);
        assert!(!directory
            .join(format!("state.json.tmp-{}", std::process::id()))
            .exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn corrupt_state_is_backed_up_and_recovered() {
        let directory = fixture("corrupt");
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("state.json"), "{not json").unwrap();
        let loaded = load(&directory);
        assert!(loaded.recovered);
        assert!(!directory.join("state.json").exists());
        assert!(fs::read_dir(&directory).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("state.json.corrupt-")
        }));
        fs::remove_dir_all(directory).unwrap();
    }
}
