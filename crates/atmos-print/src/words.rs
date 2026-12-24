use crate::day::{night_at, Day};
use crate::math::{clamp, js_round};

/// Exact port of `scene.js:hourLabel`.
pub fn hour_label(h: f64, clock: u8) -> String {
    let n = ((js_round(h) as i64 % 24) + 24) % 24;
    if clock == 24 {
        return format!("{n:02}:00");
    }
    if n == 0 {
        "Midnight".to_string()
    } else if n == 12 {
        "Noon".to_string()
    } else if n < 12 {
        format!("{n} am")
    } else {
        format!("{} pm", n - 12)
    }
}

/// Exact port of `scene.js:timeLabel`.
pub fn time_label(v: f64, clock: u8) -> String {
    let m = js_round(v * 60.0) as i64;
    let h = m.div_euclid(60) % 24;
    let mm = m.rem_euclid(60);
    if clock == 24 {
        return format!("{h:02}:{mm:02}");
    }
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{h12}:{mm:02} {}", if h < 12 { "am" } else { "pm" })
}

/// Exact port of `scene.js:conditionLabel`.
pub fn condition_label(day: &Day, hour: f64, clock: u8) -> String {
    let h_idx = clamp(js_round(hour), 0.0, day.last as f64) as usize;
    let h = h_idx as f64;
    let spec = &day.hours[h_idx];
    if let Some(label) = spec.label.as_deref() {
        if !label.is_empty() {
            return label.to_string();
        }
    }
    let condition = spec.condition;
    let i = spec.intensity.unwrap_or(0.75);
    match condition {
        "storm" => "Thunderstorm".to_string(),
        "rain" => {
            if i < 0.45 {
                "Light rain"
            } else if i > 0.85 {
                "Heavy rain"
            } else {
                "Rain"
            }
            .to_string()
        }
        "snow" => {
            if i < 0.45 {
                "Light snow"
            } else if i > 0.85 {
                "Heavy snow"
            } else {
                "Snow"
            }
            .to_string()
        }
        "fog" => {
            if h_idx > 3 && h_idx < 10 {
                "Morning mist"
            } else if i < 0.5 {
                "Mist"
            } else {
                "Fog"
            }
            .to_string()
        }
        "cloudy" => "Cloudy".to_string(),
        "wind" => "Windy".to_string(),
        _ => {
            if h <= day.sunset && h > day.sunset - 1.6 {
                return format!("Sunset {}", time_label(day.sunset, clock));
            }
            if condition == "partly-cloudy" {
                return "Partly cloudy".to_string();
            }
            if night_at(day.solar(h)) > 0.55 {
                return "Clear night".to_string();
            }
            if h < day.sunrise || h > day.sunset {
                "Clear".to_string()
            } else {
                "Sunny".to_string()
            }
        }
    }
}
