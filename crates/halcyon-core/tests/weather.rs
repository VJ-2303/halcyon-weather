use serde_json::json;

use halcyon_core::conditions::{condition, Condition};
use halcyon_core::forecast::{day_at, forecast_from, forecast_url, hour_at, places_from, search_url};
use halcyon_core::scheduler::{retry_delay_ms, same_place, Scheduler};
use halcyon_core::settings::{ForecastEntry, HereLocation, SavedState};
use halcyon_core::units::{day_name, region_units, temperature, units_of, ClockFormat, TempUnit};

const T0: f64 = 1_792_886_400.0; // Date.UTC(2026, 9, 25, 0, 0) / 1000

fn sample_answer(
    bad_hour5: bool,
    custom_current: Option<serde_json::Value>,
    custom_tz: Option<&str>,
) -> serde_json::Value {
    let h_times: Vec<f64> = (0..96).map(|i| T0 + (i as f64) * 3600.0).collect();
    let h_temps: Vec<serde_json::Value> = (0..96)
        .map(|i| {
            if bad_hour5 && i == 5 {
                json!("hot")
            } else {
                json!(10)
            }
        })
        .collect();
    let h_codes: Vec<i32> = vec![1; 96];
    let d_times: Vec<f64> = (0..4).map(|d| T0 + (d as f64) * 86400.0).collect();
    let d_sunrise: Vec<f64> = (0..4)
        .map(|d| T0 + (d as f64) * 86400.0 + 6.7 * 3600.0)
        .collect();
    let d_sunset: Vec<f64> = (0..4)
        .map(|d| T0 + (d as f64) * 86400.0 + 16.8 * 3600.0)
        .collect();
    let current = custom_current.unwrap_or_else(|| {
        json!({
            "time": T0 + 24.0 * 3600.0 + 10.0 * 3600.0,
            "temperature_2m": 11,
            "is_day": 1,
            "weather_code": 2,
        })
    });
    json!({
        "timezone": custom_tz.unwrap_or("Europe/London"),
        "utc_offset_seconds": 0,
        "elevation": 16,
        "current": current,
        "hourly": {
            "time": h_times,
            "temperature_2m": h_temps,
            "weather_code": h_codes,
        },
        "daily": {
            "time": d_times,
            "weather_code": [61, 2, 3, 3],
            "temperature_2m_max": [12, 13, 18, 10],
            "temperature_2m_min": [7, 9, 10, 4],
            "sunrise": d_sunrise,
            "sunset": d_sunset,
        }
    })
}

#[test]
fn conditions_match_spec() {
    assert_eq!(
        condition(0, true),
        Condition {
            text: "Clear",
            icon: "clear"
        }
    );
    assert_eq!(
        condition(0, false),
        Condition {
            text: "Clear",
            icon: "clear-night"
        }
    );
    assert_eq!(
        condition(2, false),
        Condition {
            text: "Partly cloudy",
            icon: "partly-night"
        }
    );
    assert_eq!(condition(80, false).icon, "showers-night");
    assert_eq!(condition(3, true).icon, "overcast");
    assert_eq!(condition(73, true).text, "Snow");
    assert_eq!(condition(999, true).text, "—");
    assert_eq!(condition(999, true).icon, "cloudy");
    // Ensure non-night-capable icons keep their base icon name at night.
    assert_eq!(condition(3, false).icon, "overcast");
    assert_eq!(condition(61, false).icon, "rain");
    assert_eq!(condition(95, false).icon, "thunder");
}

#[test]
fn open_meteo_urls_and_parsing_match_spec() {
    let url = forecast_url(51.50741234, -0.1278);
    assert!(url.starts_with("https://api.open-meteo.com/v1/forecast?"));
    assert!(url.contains("latitude=51.5074"));
    assert!(url.contains("longitude=-0.1278"));
    assert!(url.contains("timeformat=unixtime"));
    assert!(url.contains("forecast_days=16"));
    assert!(url.contains("past_days=1"));
    assert!(url.contains("weather_code"));

    let s_url = search_url("  São Paulo ", "pt");
    assert!(s_url.contains("name=S%C3%A3o%20Paulo&count=8&language=pt"));
    let s_bad_lang = search_url("x", "../");
    assert!(s_bad_lang.contains("language=en"));

    let raw = sample_answer(true, None, None);
    let fc = forecast_from(&raw).expect("valid forecast");
    assert_eq!(fc.current.temperature, 11.0);
    assert!(fc.current.is_day);
    assert_eq!(fc.hourly.time[0], T0 * 1000.0);
    assert_eq!(fc.hourly.temperature[5], None);
    assert_eq!(
        fc.daily.sunrise[1],
        Some((T0 + 86400.0 + 6.7 * 3600.0) * 1000.0)
    );
    assert_eq!(fc.timezone.as_deref(), Some("Europe/London"));

    // Invalid timezone rejected
    assert_eq!(
        forecast_from(&sample_answer(false, None, Some("x<script>")))
            .unwrap()
            .timezone,
        None
    );
    // Missing fields rejected
    assert!(forecast_from(&json!({})).is_none());
    assert!(forecast_from(&sample_answer(false, Some(json!({"time": 1})), None)).is_none());
    // is_day null/missing defaults to true (JS `isDay !== 0`)
    assert!(
        forecast_from(&sample_answer(
            false,
            Some(json!({"time": 1, "temperature_2m": 5})),
            None
        ))
        .unwrap()
        .current
        .is_day
    );
    assert!(
        !forecast_from(&sample_answer(
            false,
            Some(json!({"time": 1, "temperature_2m": 5, "is_day": 0})),
            None
        ))
        .unwrap()
        .current
        .is_day
    );

    let now_ms = (T0 + 24.0 * 3600.0 + 10.5 * 3600.0) * 1000.0;
    assert_eq!(hour_at(&fc.hourly, now_ms), Some(34));
    assert_eq!(day_at(&fc.daily, now_ms), Some(1));
    // DST fall-back 25-hour day: next day starts at T0 + 25h, so T0 + 24.5h stays in day 0 (< 26h)
    let dst_daily = halcyon_core::forecast::DailyForecast {
        time: vec![T0 * 1000.0, (T0 + 25.0 * 3600.0) * 1000.0],
        code: vec![Some(1.0), Some(1.0)],
        max: vec![Some(12.0), Some(12.0)],
        min: vec![Some(7.0), Some(7.0)],
        sunrise: vec![None, None],
        sunset: vec![None, None],
    };
    assert_eq!(day_at(&dst_daily, (T0 + 24.5 * 3600.0) * 1000.0), Some(0));

    let places = places_from(&json!({
        "results": [
            { "id": 2267057, "name": "Lisbon", "latitude": 38.7, "longitude": -9.1, "admin1": "Lisbon\u{202E}", "country": "Portugal", "country_code": "pt" },
            { "name": "Nowhere", "latitude": 300, "longitude": 0 },
            { "name": "No id", "latitude": 1, "longitude": 2 }
        ]
    }));
    assert_eq!(places.len(), 2);
    assert_eq!(
        (
            places[0].id.as_str(),
            places[0].name.as_str(),
            places[0].sub.as_str(),
            places[0].country.as_str()
        ),
        ("om2267057", "Lisbon", "Lisbon, Portugal", "PT")
    );
    assert_eq!(
        (
            places[1].id.as_str(),
            places[1].name.as_str(),
            places[1].sub.as_str(),
            places[1].country.as_str()
        ),
        ("at1.000,2.000", "No id", "", "")
    );
}

#[test]
fn units_and_day_names_match_spec() {
    let us = region_units("en-US");
    assert_eq!((us.temperature, us.clock), (TempUnit::F, ClockFormat::H12));
    let gb = region_units("en-GB");
    assert_eq!((gb.temperature, gb.clock), (TempUnit::C, ClockFormat::H24));
    let saved = json!({ "temperature": "f", "clock": "sundial" });
    let de = units_of(Some(&saved), "de-DE");
    assert_eq!((de.temperature, de.clock), (TempUnit::F, ClockFormat::H24));

    let metric = region_units("de-DE");
    assert_eq!(temperature(Some(-0.4), metric, false), "0°");
    assert_eq!(temperature(Some(20.0), us, false), "68°");
    assert_eq!(temperature(Some(20.0), us, true), "68°F");
    assert_eq!(temperature(None, metric, false), "–");
    assert_eq!(
        day_name(2, 1, T0 * 1000.0, Some("Europe/London")),
        "Tomorrow"
    );
    assert_eq!(day_name(1, 1, T0 * 1000.0, Some("Europe/London")), "Today");
    assert_eq!(
        day_name(0, 1, T0 * 1000.0, Some("Europe/London")),
        "Yesterday"
    );
}

#[test]
fn scheduler_backoff_and_stale_retention() {
    let mut sched = Scheduler::new();
    let kept = ForecastEntry {
        at: 1000.0,
        lat: 51.5,
        lon: -0.13,
        label: "London".to_string(),
        forecast: forecast_from(&sample_answer(false, None, None)),
        error: None,
        failed_at: None,
    };
    assert!(same_place(&kept, 51.5005, -0.1305));
    assert!(!same_place(&kept, 51.51, -0.13));

    // Stale forecast preserved when refresh fails for same place
    let failed = sched.record_failure(
        "om1",
        51.5,
        -0.13,
        "London".into(),
        Some(&kept),
        "Can’t reach Open-Meteo".into(),
        2000.0,
    );
    assert!(failed.forecast.is_some());
    assert_eq!(failed.error.as_deref(), Some("Can’t reach Open-Meteo"));
    assert_eq!(sched.failures_for("om1"), 1);
    assert_eq!(retry_delay_ms(1), 60_000.0);
    assert_eq!(retry_delay_ms(2), 180_000.0);
    assert_eq!(retry_delay_ms(3), 600_000.0);
    assert_eq!(retry_delay_ms(4), 1_800_000.0);
    assert_eq!(retry_delay_ms(9), 1_800_000.0);

    // Different coordinates clear stale forecast
    let moved = sched.record_failure(
        "here",
        40.0,
        -74.0,
        "Here".into(),
        Some(&kept),
        "Err".into(),
        3000.0,
    );
    assert!(moved.forecast.is_none());

    // Prune drops removed places
    let mut map = std::collections::BTreeMap::new();
    map.insert("gone".to_string(), kept);
    let here = HereLocation {
        lat: 51.5,
        lon: -0.13,
        label: Some("London".into()),
    };
    assert!(sched.prune(&SavedState::default(), Some(&here), &mut map));
    assert!(map.is_empty());
}
