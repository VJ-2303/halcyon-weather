use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
pub const SEARCH_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
pub const DAYS: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurrentForecast {
    pub time: f64,
    pub temperature: f64,
    #[serde(rename = "isDay")]
    pub is_day: bool,
    pub code: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HourlyForecast {
    pub time: Vec<f64>,
    pub temperature: Vec<Option<f64>>,
    pub code: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyForecast {
    pub time: Vec<f64>,
    pub code: Vec<Option<f64>>,
    pub max: Vec<Option<f64>>,
    pub min: Vec<Option<f64>>,
    pub sunrise: Vec<Option<f64>>,
    pub sunset: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Forecast {
    pub timezone: Option<String>,
    #[serde(rename = "utcOffset")]
    pub utc_offset: f64,
    pub elevation: Option<f64>,
    pub current: CurrentForecast,
    pub hourly: HourlyForecast,
    pub daily: DailyForecast,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub sub: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

/// Formats a coordinate with exactly 4 fractional digits.
fn coordinate(value: f64) -> String {
    format!("{value:.4}")
}

/// Forecast API URL for a latitude/longitude pair.
pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "{FORECAST_URL}?latitude={}&longitude={}&timezone=auto&timeformat=unixtime&forecast_days={DAYS}&past_days=1&current=temperature_2m%2Cis_day%2Cweather_code&hourly=temperature_2m%2Cweather_code&daily=weather_code%2Ctemperature_2m_max%2Ctemperature_2m_min%2Csunrise%2Csunset",
        coordinate(lat),
        coordinate(lon),
    )
}

/// Geocoding search API URL.
pub fn search_url(query: &str, language: &str) -> String {
    let bytes = language.as_bytes();
    let lang = if bytes.len() == 2 && bytes[0].is_ascii_lowercase() && bytes[1].is_ascii_lowercase()
    {
        language
    } else {
        "en"
    };
    let trimmed: String = query.trim().chars().take(60).collect();
    let encoded = urlencoding::encode(&trimmed);
    format!("{SEARCH_URL}?name={encoded}&count=8&language={lang}&format=json")
}

/// Returns true for Unicode categories `Cc`, `Cf`, `Zl`, `Zp` (matching JS `/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu`).
pub(crate) fn is_control_or_format(ch: char) -> bool {
    let u = ch as u32;
    // Cc: C0 + DEL + C1
    if u <= 0x1F || (0x7F..=0x9F).contains(&u) {
        return true;
    }
    // Zl, Zp
    if u == 0x2028 || u == 0x2029 {
        return true;
    }
    // Cf: format characters (soft hyphen, bidi marks/overrides, zero-width, BOM, etc.)
    matches!(
        u,
        0x00AD
            | 0x0600..=0x0605
            | 0x061C
            | 0x06DD
            | 0x070F
            | 0x0890..=0x0891
            | 0x08E2
            | 0x180E
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x2064
            | 0x2066..=0x206F
            | 0xFEFF
            | 0xFFF9..=0xFFFB
            | 0x110BD
            | 0x110CD
            | 0x13430..=0x1343F
            | 0x1BCA0..=0x1BCA3
            | 0x1D173..=0x1D17A
            | 0xE0001
            | 0xE0020..=0xE007F
    )
}

fn clean_text(value: Option<&Value>, max: usize) -> String {
    let Some(s) = value.and_then(Value::as_str) else {
        return String::new();
    };
    let replaced: String = s
        .chars()
        .map(|c| if is_control_or_format(c) { ' ' } else { c })
        .collect();
    let collapsed = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(max).collect()
}

fn json_num(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64).filter(|v| v.is_finite())
}

fn json_ms(value: Option<&Value>) -> Option<f64> {
    json_num(value).map(|v| v * 1000.0)
}

fn is_valid_iana_timezone(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let mut parts = s.split('/');
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty() || !first.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_') {
        return false;
    }
    for part in parts {
        if part.is_empty()
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-'))
        {
            return false;
        }
    }
    true
}

fn series_num(block: Option<&Value>, field: &str, length: usize) -> Vec<Option<f64>> {
    let arr = block.and_then(|b| b.get(field)).and_then(Value::as_array);
    (0..length)
        .map(|i| json_num(arr.and_then(|a| a.get(i))))
        .collect()
}

fn series_ms(block: Option<&Value>, field: &str, length: usize) -> Vec<Option<f64>> {
    let arr = block.and_then(|b| b.get(field)).and_then(Value::as_array);
    (0..length)
        .map(|i| json_ms(arr.and_then(|a| a.get(i))))
        .collect()
}

/// Parses an Open-Meteo forecast response; missing or invalid fields become `None`.
pub fn forecast_from(answer: &Value) -> Option<Forecast> {
    let obj = answer.as_object()?;
    let raw_current = obj.get("current")?.as_object()?;
    let raw_hourly = obj.get("hourly")?;
    let raw_daily = obj.get("daily")?;
    let raw_h_times = raw_hourly.get("time")?.as_array()?;
    let raw_d_times = raw_daily.get("time")?.as_array()?;

    let hour_times: Option<Vec<f64>> = raw_h_times
        .iter()
        .take(24 * (DAYS + 2))
        .map(|v| json_ms(Some(v)))
        .collect();
    let day_times: Option<Vec<f64>> = raw_d_times
        .iter()
        .take(DAYS + 2)
        .map(|v| json_ms(Some(v)))
        .collect();
    let hour_times = hour_times?;
    let day_times = day_times?;
    if hour_times.is_empty() || day_times.is_empty() {
        return None;
    }

    let cur_time = json_ms(raw_current.get("time"))?;
    let cur_temp = json_num(raw_current.get("temperature_2m"))?;
    let cur_code = json_num(raw_current.get("weather_code"));
    let is_day_raw = json_num(raw_current.get("is_day"));
    let is_day = is_day_raw != Some(0.0);

    let tz_clean = clean_text(obj.get("timezone"), 64);
    let timezone = if is_valid_iana_timezone(&tz_clean) {
        Some(tz_clean)
    } else {
        None
    };

    let h_len = hour_times.len();
    let d_len = day_times.len();

    Some(Forecast {
        timezone,
        utc_offset: json_num(obj.get("utc_offset_seconds")).unwrap_or(0.0),
        elevation: json_num(obj.get("elevation")),
        current: CurrentForecast {
            time: cur_time,
            temperature: cur_temp,
            is_day,
            code: cur_code,
        },
        hourly: HourlyForecast {
            time: hour_times,
            temperature: series_num(Some(raw_hourly), "temperature_2m", h_len),
            code: series_num(Some(raw_hourly), "weather_code", h_len),
        },
        daily: DailyForecast {
            time: day_times,
            code: series_num(Some(raw_daily), "weather_code", d_len),
            max: series_num(Some(raw_daily), "temperature_2m_max", d_len),
            min: series_num(Some(raw_daily), "temperature_2m_min", d_len),
            sunrise: series_ms(Some(raw_daily), "sunrise", d_len),
            sunset: series_ms(Some(raw_daily), "sunset", d_len),
        },
    })
}

/// Parses Open-Meteo geocoding search results.
pub fn places_from(answer: &Value) -> Vec<Place> {
    let Some(results) = answer.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for place in results.iter().take(8) {
        let name = clean_text(place.get("name"), 80);
        let (Some(lat), Some(lon)) = (
            json_num(place.get("latitude")),
            json_num(place.get("longitude")),
        ) else {
            continue;
        };
        if name.is_empty() || !valid_point(lat, lon) {
            continue;
        }
        let admin1 = clean_text(place.get("admin1"), 60);
        let country_name = clean_text(place.get("country"), 60);
        let sub = [admin1, country_name]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let country = clean_text(place.get("country_code"), 2).to_uppercase();
        let id = place
            .get("id")
            .and_then(|v| {
                if let Some(i) = v.as_i64() {
                    if i.abs() <= 9_007_199_254_740_991 {
                        return Some(format!("om{i}"));
                    }
                }
                None
            })
            .unwrap_or_else(|| point_id(lat, lon));
        out.push(Place {
            id,
            name,
            sub,
            country,
            lat,
            lon,
        });
    }
    out
}

pub fn valid_point(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
}

pub fn point_id(lat: f64, lon: f64) -> String {
    format!("at{lat:.3},{lon:.3}")
}

/// The index in `hourly.time` containing `time` (ms), or `None`.
pub fn hour_at(hourly: &HourlyForecast, time: f64) -> Option<usize> {
    for (i, &t) in hourly.time.iter().enumerate().rev() {
        if t <= time {
            return if time - t < 3_600_000.0 {
                Some(i)
            } else {
                None
            };
        }
    }
    None
}

/// The index in `daily.time` containing `time` (ms), or `None` (26 h window handles DST fall-back).
pub fn day_at(daily: &DailyForecast, time: f64) -> Option<usize> {
    for (i, &t) in daily.time.iter().enumerate().rev() {
        if t <= time {
            return if time - t < 26.0 * 3_600_000.0 {
                Some(i)
            } else {
                None
            };
        }
    }
    None
}
