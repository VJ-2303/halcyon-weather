use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{de::DeserializeOwned, Serialize};

use crate::settings::{ForecastEntry, SavedState};

fn xdg_dir(env_var: &str, fallback_suffix: &str) -> PathBuf {
    if let Ok(dir) = std::env::var(env_var) {
        if !dir.is_empty() {
            return PathBuf::from(dir).join("atmos-weather");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(fallback_suffix)
        .join("atmos-weather")
}

pub fn state_path() -> PathBuf {
    xdg_dir("XDG_CONFIG_HOME", ".config").join("state.json")
}

pub fn forecasts_path() -> PathBuf {
    xdg_dir("XDG_CACHE_HOME", ".cache").join("forecasts.json")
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

pub fn load_state() -> SavedState {
    load_json(&state_path())
}

pub fn save_state(state: &SavedState) -> io::Result<()> {
    save_json_atomic(&state_path(), state)
}

pub fn load_forecasts() -> BTreeMap<String, ForecastEntry> {
    load_json(&forecasts_path())
}

pub fn save_forecasts(forecasts: &BTreeMap<String, ForecastEntry>) -> io::Result<()> {
    save_json_atomic(&forecasts_path(), forecasts)
}
