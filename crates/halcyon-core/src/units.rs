use chrono::{DateTime, Datelike, Utc, Weekday};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TempUnit {
    C,
    F,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockFormat {
    #[serde(rename = "24")]
    H24,
    #[serde(rename = "12")]
    H12,
}

impl ClockFormat {
    pub fn hours(self) -> u8 {
        match self {
            Self::H24 => 24,
            Self::H12 => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Units {
    pub temperature: TempUnit,
    pub clock: ClockFormat,
}

fn extract_region(locale: &str) -> String {
    let norm = locale.replace('_', "-");
    let parts: Vec<&str> = norm.split('-').collect();
    for part in parts.iter().skip(1) {
        if part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()) {
            return part.to_ascii_uppercase();
        }
    }
    String::new()
}

fn locale_uses_12h(locale: &str) -> bool {
    let norm = locale.replace('_', "-").to_ascii_lowercase();
    let region = extract_region(&norm);
    // Exact common 12-hour regions matching CLDR / Intl.DateTimeFormat({ hour: 'numeric' }).resolvedOptions().hour12
    matches!(
        region.as_str(),
        "US" | "AU" | "NZ" | "PH" | "IN" | "MY" | "SG" | "EG" | "SA" | "CO" | "PK" | "BD"
    ) || norm == "en"
}

/// Detect system locale from `LC_TIME` / `LC_ALL` / `LANG`.
pub fn system_locale() -> String {
    for var in ["LC_TIME", "LC_ALL", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.split('.').next().unwrap_or(&val).trim();
            if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                return trimmed.replace('_', "-");
            }
        }
    }
    "en-GB".to_string()
}

/// Default units for a locale region.
pub fn region_units(locale: &str) -> Units {
    let region = extract_region(locale);
    let temperature = match region.as_str() {
        "US" | "LR" | "MM" => TempUnit::F,
        _ => TempUnit::C,
    };
    let clock = if locale_uses_12h(locale) {
        ClockFormat::H12
    } else {
        ClockFormat::H24
    };
    Units { temperature, clock }
}

/// Units from saved settings, falling back to locale defaults.
pub fn units_of(saved: Option<&Value>, locale: &str) -> Units {
    let fallback = region_units(locale);
    let Some(obj) = saved.and_then(Value::as_object) else {
        return fallback;
    };
    let temperature = match obj.get("temperature").and_then(Value::as_str) {
        Some("c") => TempUnit::C,
        Some("f") => TempUnit::F,
        _ => fallback.temperature,
    };
    let clock = match obj.get("clock").and_then(Value::as_str) {
        Some("24") => ClockFormat::H24,
        Some("12") => ClockFormat::H12,
        _ => fallback.clock,
    };
    Units { temperature, clock }
}

pub fn units_to_value(units: Units) -> Value {
    serde_json::json!({
        "temperature": match units.temperature { TempUnit::C => "c", TempUnit::F => "f" },
        "clock": match units.clock { ClockFormat::H24 => "24", ClockFormat::H12 => "12" },
    })
}

pub fn to_temperature(c: f64, units: Units) -> f64 {
    match units.temperature {
        TempUnit::F => c * 9.0 / 5.0 + 32.0,
        TempUnit::C => c,
    }
}

/// Exact JS `Math.round(x)` (half toward +∞).
#[inline]
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Formats a temperature: en-dash for non-finite/None, `-0` guard.
pub fn temperature(c: Option<f64>, units: Units, with_unit: bool) -> String {
    let Some(val) = c.filter(|v| v.is_finite()) else {
        return "–".to_string();
    };
    let rounded = js_round(to_temperature(val, units)) as i64;
    let suffix = if with_unit {
        match units.temperature {
            TempUnit::F => "F",
            TempUnit::C => "C",
        }
    } else {
        ""
    };
    format!("{rounded}°{suffix}")
}

fn short_weekday_en(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

/// Short weekday name (Mon, Tue…) in the place's IANA time zone.
pub fn weekday(time_ms: f64, timezone: Option<&str>) -> String {
    let secs = (time_ms / 1000.0).floor() as i64;
    let dt_utc = DateTime::<Utc>::from_timestamp(secs, 0).unwrap_or(DateTime::<Utc>::UNIX_EPOCH);
    if let Some(tz_name) = timezone {
        if let Ok(tz) = tz_name.parse::<Tz>() {
            return short_weekday_en(dt_utc.with_timezone(&tz).weekday()).to_string();
        }
    }
    short_weekday_en(dt_utc.weekday()).to_string()
}

/// Full weekday name for a timestamp in a timezone.
pub fn day_name(index: usize, today: usize, time_ms: f64, timezone: Option<&str>) -> String {
    if index == today {
        "Today".to_string()
    } else if index == today + 1 {
        "Tomorrow".to_string()
    } else if index + 1 == today {
        "Yesterday".to_string()
    } else {
        weekday(time_ms, timezone)
    }
}
