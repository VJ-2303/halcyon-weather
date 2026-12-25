use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::conditions::condition;
use crate::forecast::{
    day_at, forecast_from, forecast_url, places_from, search_url, Forecast, Place,
};
use crate::settings::{
    kept_for, place_for, places_of, ForecastEntry, HereLocation, SavedState, HERE,
};
use crate::units::{temperature, units_of};

pub const FRESH_MS: f64 = 15.0 * 60_000.0;
pub const RETRY_MS: [f64; 4] = [60_000.0, 3.0 * 60_000.0, 10.0 * 60_000.0, 30.0 * 60_000.0];

pub fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs_f64()
        * 1000.0
}

/// Exact port of `boot.js:samePlace`.
pub fn same_place(kept: &ForecastEntry, lat: f64, lon: f64) -> bool {
    (kept.lat - lat).abs() < 1e-3 && (kept.lon - lon).abs() < 1e-3
}

pub fn retry_delay_ms(tries: usize) -> f64 {
    if tries == 0 {
        return 0.0;
    }
    RETRY_MS[tries.min(RETRY_MS.len()) - 1]
}

fn fetch_json(url: &str) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent
        .get(url)
        .call()
        .map_err(|_| "Can’t reach Open-Meteo".to_string())?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("Open-Meteo answered {status}"));
    }
    response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_json::<Value>()
        .map_err(|_| "Open-Meteo’s answer wasn’t a forecast".to_string())
}

fn truncate_error(msg: String) -> String {
    msg.chars().take(120).collect()
}

/// Blocking Open-Meteo city search matching `boot.js:search`.
pub fn search_places(query: &str, language: &str) -> Result<Vec<Place>, String> {
    let words = query.trim();
    if words.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let lang: String = language.chars().take(2).collect::<String>().to_lowercase();
    let json = fetch_json(&search_url(words, &lang))?;
    Ok(places_from(&json))
}

/// Blocking single-place forecast fetch matching `boot.js:refresh`.
pub fn fetch_forecast(lat: f64, lon: f64) -> Result<Forecast, String> {
    let json = fetch_json(&forecast_url(lat, lon))?;
    forecast_from(&json).ok_or_else(|| "Open-Meteo’s answer wasn’t a forecast".to_string())
}

/// Exact port of `boot.js:line(forecast)`: `'14° Light rain · H 17° L 9°'`.
pub fn forecast_line(forecast: &Forecast, state: &SavedState, locale: &str, now: f64) -> String {
    let units = units_of(state.units.as_ref(), locale);
    let c = &forecast.current;
    let cond = condition(c.code.unwrap_or(-1.0) as i32, c.is_day);
    let range = match day_at(&forecast.daily, now) {
        Some(today) => format!(
            " · H {} L {}",
            temperature(
                forecast.daily.max.get(today).copied().flatten(),
                units,
                false
            ),
            temperature(
                forecast.daily.min.get(today).copied().flatten(),
                units,
                false
            ),
        ),
        None => String::new(),
    };
    format!(
        "{} {}{}",
        temperature(Some(c.temperature), units, false),
        cond.text,
        range
    )
}

#[derive(Default)]
pub struct Scheduler {
    failures: HashMap<String, usize>,
}

impl Scheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn should_fetch(
        &self,
        key: &str,
        state: &SavedState,
        here: Option<&HereLocation>,
        forecasts: &BTreeMap<String, ForecastEntry>,
        now: f64,
        force: bool,
    ) -> bool {
        let Some(place) = place_for(key, state, here) else {
            return false;
        };
        if force {
            return true;
        }
        let kept = kept_for(forecasts, Some(&place.key));
        if let Some(k) = kept {
            if same_place(k, place.lat, place.lon) && (now - k.at) < FRESH_MS {
                return false;
            }
            let tries = self.failures.get(&place.key).copied().unwrap_or(0);
            if tries > 0 {
                if let Some(failed_at) = k.failed_at {
                    if (now - failed_at) < retry_delay_ms(tries) {
                        return false;
                    }
                }
            }
        }
        true
    }

    pub fn record_success(
        &mut self,
        key: &str,
        lat: f64,
        lon: f64,
        label: String,
        forecast: Forecast,
        now: f64,
    ) -> ForecastEntry {
        self.failures.remove(key);
        ForecastEntry {
            at: now,
            lat,
            lon,
            label,
            forecast: Some(forecast),
            error: None,
            failed_at: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_failure(
        &mut self,
        key: &str,
        lat: f64,
        lon: f64,
        label: String,
        kept: Option<&ForecastEntry>,
        error: String,
        now: f64,
    ) -> ForecastEntry {
        let tries = self.failures.entry(key.to_string()).or_insert(0);
        *tries += 1;
        let msg = truncate_error(error);
        if let Some(k) = kept.filter(|k| same_place(k, lat, lon)) {
            ForecastEntry {
                at: k.at,
                lat: k.lat,
                lon: k.lon,
                label: k.label.clone(),
                forecast: k.forecast.clone(),
                error: Some(msg),
                failed_at: Some(now),
            }
        } else {
            ForecastEntry {
                at: 0.0,
                lat,
                lon,
                label,
                forecast: None,
                error: Some(msg),
                failed_at: Some(now),
            }
        }
    }

    pub fn failures_for(&self, key: &str) -> usize {
        self.failures.get(key).copied().unwrap_or(0)
    }

    /// Prune cached forecasts whose place keys are no longer active.
    pub fn prune(
        &mut self,
        state: &SavedState,
        here: Option<&HereLocation>,
        forecasts: &mut BTreeMap<String, ForecastEntry>,
    ) -> bool {
        let mut active = HashSet::new();
        if here.is_some() {
            active.insert(HERE.to_string());
        }
        for p in places_of(state) {
            active.insert(p.id);
        }
        let before = forecasts.len();
        forecasts.retain(|k, _| active.contains(k));
        self.failures.retain(|k, _| active.contains(k));
        forecasts.len() != before
    }

    /// Refresh a single place synchronously (call from background thread).
    pub fn refresh_blocking(
        &mut self,
        key: &str,
        state: &SavedState,
        here: Option<&HereLocation>,
        kept: Option<&ForecastEntry>,
        force: bool,
        now: f64,
    ) -> Option<ForecastEntry> {
        let place = place_for(key, state, here)?;
        if !force {
            if let Some(k) = kept {
                if same_place(k, place.lat, place.lon) && (now - k.at) < FRESH_MS {
                    return Some(k.clone());
                }
            }
        }
        match fetch_forecast(place.lat, place.lon) {
            Ok(fc) => {
                Some(self.record_success(&place.key, place.lat, place.lon, place.name, fc, now))
            }
            Err(err) => Some(
                self.record_failure(&place.key, place.lat, place.lon, place.name, kept, err, now),
            ),
        }
    }
}
