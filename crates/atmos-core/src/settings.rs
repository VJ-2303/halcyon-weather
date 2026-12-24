use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::forecast::{is_control_or_format, valid_point, Forecast, Place};

pub const PLACES_MAX: usize = 12;
pub const HERE: &str = "here";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HereLocation {
    pub lat: f64,
    pub lon: f64,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedPlace {
    pub key: String,
    pub name: String,
    pub sub: String,
    pub lat: f64,
    pub lon: f64,
    pub here: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForecastEntry {
    pub at: f64,
    pub lat: f64,
    pub lon: f64,
    pub label: String,
    pub forecast: Option<Forecast>,
    pub error: Option<String>,
    #[serde(rename = "failedAt")]
    pub failed_at: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedState {
    #[serde(default)]
    pub places: Vec<Place>,
    #[serde(default)]
    pub shown: Option<String>,
    #[serde(default)]
    pub units: Option<Value>,
}

fn clean_setting_text(value: Option<&Value>, max: usize) -> String {
    let Some(s) = value.and_then(Value::as_str) else {
        return String::new();
    };
    s.chars()
        .map(|c| if is_control_or_format(c) { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(max)
        .collect()
}

/// Exact port of `src/settings.js:placesOf`. Accepts arbitrary JSON value for parity validation.
pub fn places_of_value(raw: Option<&Value>) -> Vec<Place> {
    let Some(list) = raw.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    seen.insert(HERE.to_string());
    let mut out = Vec::new();
    for item in list {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let id = clean_setting_text(obj.get("id"), 40);
        let (Some(lat), Some(lon)) = (
            obj.get("lat").and_then(Value::as_f64),
            obj.get("lon").and_then(Value::as_f64),
        ) else {
            continue;
        };
        if id.is_empty() || seen.contains(&id) || !valid_point(lat, lon) {
            continue;
        }
        seen.insert(id.clone());
        let name = clean_setting_text(obj.get("name"), 80);
        out.push(Place {
            id,
            name: if name.is_empty() {
                "A place".to_string()
            } else {
                name
            },
            sub: clean_setting_text(obj.get("sub"), 120),
            country: clean_setting_text(obj.get("country"), 2),
            lat,
            lon,
        });
        if out.len() >= PLACES_MAX {
            break;
        }
    }
    out
}

pub fn places_of(state: &SavedState) -> Vec<Place> {
    let mut seen = HashSet::new();
    seen.insert(HERE.to_string());
    let mut out = Vec::new();
    for p in &state.places {
        let id: String = p
            .id
            .chars()
            .map(|c| if is_control_or_format(c) { ' ' } else { c })
            .collect::<String>()
            .trim()
            .chars()
            .take(40)
            .collect();
        if id.is_empty() || seen.contains(&id) || !valid_point(p.lat, p.lon) {
            continue;
        }
        seen.insert(id.clone());
        let name: String = p
            .name
            .chars()
            .map(|c| if is_control_or_format(c) { ' ' } else { c })
            .collect::<String>()
            .trim()
            .chars()
            .take(80)
            .collect();
        out.push(Place {
            id,
            name: if name.is_empty() {
                "A place".to_string()
            } else {
                name
            },
            sub: p
                .sub
                .chars()
                .map(|c| if is_control_or_format(c) { ' ' } else { c })
                .collect::<String>()
                .trim()
                .chars()
                .take(120)
                .collect(),
            country: p
                .country
                .chars()
                .map(|c| if is_control_or_format(c) { ' ' } else { c })
                .collect::<String>()
                .trim()
                .chars()
                .take(2)
                .collect(),
            lat: p.lat,
            lon: p.lon,
        });
        if out.len() >= PLACES_MAX {
            break;
        }
    }
    out
}

/// `'home'`: your location when present, else your first saved place.
pub fn home_key(state: &SavedState, here: Option<&HereLocation>) -> Option<String> {
    if here.is_some() {
        return Some(HERE.to_string());
    }
    places_of(state).into_iter().next().map(|p| p.id)
}

/// Resolves `'here'`, `'home'`, or a place id into its current `ResolvedPlace`.
pub fn place_for(key: &str, state: &SavedState, here: Option<&HereLocation>) -> Option<ResolvedPlace> {
    let owned_home;
    let which = if key == "home" {
        owned_home = home_key(state, here)?;
        owned_home.as_str()
    } else {
        key
    };
    if which == HERE {
        let h = here?;
        let name = h
            .label
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Your location")
            .to_string();
        return Some(ResolvedPlace {
            key: HERE.to_string(),
            name,
            sub: "Your location".to_string(),
            lat: h.lat,
            lon: h.lon,
            here: true,
        });
    }
    places_of(state).into_iter().find(|p| p.id == which).map(|p| ResolvedPlace {
        key: p.id,
        name: p.name,
        sub: p.sub,
        lat: p.lat,
        lon: p.lon,
        here: false,
    })
}

/// The place currently shown: the chosen one if still present, else home.
pub fn shown_key(state: &SavedState, here: Option<&HereLocation>) -> Option<String> {
    if let Some(chosen) = state.shown.as_deref() {
        if place_for(chosen, state, here).is_some() {
            return Some(chosen.to_string());
        }
    }
    home_key(state, here)
}

pub fn kept_for<'a>(
    forecasts: &'a BTreeMap<String, ForecastEntry>,
    key: Option<&str>,
) -> Option<&'a ForecastEntry> {
    forecasts.get(key?)
}
