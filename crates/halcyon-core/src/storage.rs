use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{de::DeserializeOwned, Serialize};

use crate::settings::{ForecastEntry, SavedState};

const APP_DIR: &str = "halcyon-weather";
/// Pre-rename data directory, migrated once on first load after the rename.
const LEGACY_APP_DIR: &str = "atmos-weather";

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn home_dir() -> PathBuf {
    // Last-resort fallback (never write into the CWD): the OS temp dir.
    env_dir("HOME")
        .or_else(|| env_dir("USERPROFILE"))
        .unwrap_or_else(std::env::temp_dir)
}

/// Per-platform config directory (without the trailing `halcyon-weather`).
#[cfg(target_os = "windows")]
fn config_home() -> PathBuf {
    env_dir("APPDATA").unwrap_or_else(|| home_dir().join(".config"))
}

/// Per-platform cache directory (without the trailing `halcyon-weather`).
#[cfg(target_os = "windows")]
fn cache_home() -> PathBuf {
    env_dir("LOCALAPPDATA").unwrap_or_else(|| home_dir().join(".cache"))
}

#[cfg(target_os = "macos")]
fn config_home() -> PathBuf {
    home_dir().join("Library/Application Support")
}

#[cfg(target_os = "macos")]
fn cache_home() -> PathBuf {
    home_dir().join("Library/Caches")
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn config_home() -> PathBuf {
    env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home_dir().join(".config"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn cache_home() -> PathBuf {
    env_dir("XDG_CACHE_HOME").unwrap_or_else(|| home_dir().join(".cache"))
}

pub fn state_path() -> PathBuf {
    config_home().join(APP_DIR).join("state.json")
}

pub fn forecasts_path() -> PathBuf {
    cache_home().join(APP_DIR).join("forecasts.json")
}

fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(bytes) = fs::read(path) else {
        return T::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn save_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let data =
        serde_json::to_vec(value).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// One-time migration: copy a legacy data file over only if the new
/// location does not exist yet. Best-effort; failures are ignored.
fn migrate_legacy(new_path: &Path, legacy_path: &Path) {
    if new_path.exists() || !legacy_path.exists() {
        return;
    }
    if let Some(parent) = new_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::copy(legacy_path, new_path);
}

pub fn load_state() -> SavedState {
    migrate_legacy(
        &state_path(),
        &state_path()
            .parent()
            .unwrap_or(Path::new(""))
            .with_file_name(LEGACY_APP_DIR)
            .join("state.json"),
    );
    load_json(&state_path())
}

pub fn save_state(state: &SavedState) -> io::Result<()> {
    save_json_atomic(&state_path(), state)
}

pub fn load_forecasts() -> BTreeMap<String, ForecastEntry> {
    migrate_legacy(
        &forecasts_path(),
        &forecasts_path()
            .parent()
            .unwrap_or(Path::new(""))
            .with_file_name(LEGACY_APP_DIR)
            .join("forecasts.json"),
    );
    load_json(&forecasts_path())
}

pub fn save_forecasts(forecasts: &BTreeMap<String, ForecastEntry>) -> io::Result<()> {
    save_json_atomic(&forecasts_path(), forecasts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_end_with_expected_files_under_app_dir() {
        let state = state_path();
        assert_eq!(state.file_name().unwrap(), "state.json");
        assert_eq!(state.parent().unwrap().file_name().unwrap(), APP_DIR);

        let cache = forecasts_path();
        assert_eq!(cache.file_name().unwrap(), "forecasts.json");
        assert_eq!(cache.parent().unwrap().file_name().unwrap(), APP_DIR);
    }

    #[test]
    fn atomic_roundtrip_and_missing_file_default() {
        let dir = std::env::temp_dir().join(format!(
            "halcyon-weather-storage-test-{}",
            std::process::id()
        ));
        let path = dir.join("nested/state.json");
        let _ = fs::remove_dir_all(&dir);

        // Missing file loads as Default instead of panicking/erroring.
        let loaded: SavedState = load_json(&path);
        assert!(loaded.places.is_empty() && loaded.shown.is_none());

        let state = SavedState {
            shown: Some("here".to_string()),
            ..Default::default()
        };
        save_json_atomic(&path, &state).unwrap();
        let loaded: SavedState = load_json(&path);
        assert_eq!(loaded.shown.as_deref(), Some("here"));

        let _ = fs::remove_dir_all(&dir);
    }
}
