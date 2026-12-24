use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

use atmos_print::{
    colour_hex, condition_label, from_weather_code, hour_label, icon_grid, ink_icon_grid,
    palette_at, pixel_icon_size, tint_for, Day, DayOptions, FrameState, HourSpec, Painter,
    SceneEngine, GRID, ICON_NAMES, LAND,
};

#[derive(Deserialize)]
struct Manifest {
    cases: Vec<Case>,
    wmo: BTreeMap<String, WmoEntry>,
    icons: BTreeMap<String, IconEntry>,
    #[serde(rename = "iconSizes")]
    icon_sizes: BTreeMap<String, f64>,
    grid: usize,
}

#[derive(Deserialize)]
struct WmoEntry {
    condition: String,
    intensity: f64,
}

#[derive(Deserialize)]
struct IconEntry {
    #[serde(rename = "dayColors")]
    day_colors: BTreeMap<String, String>,
    #[serde(rename = "nightColors")]
    night_colors: BTreeMap<String, String>,
    #[serde(rename = "inkSvgHasInk3")]
    ink_svg_has_ink3: bool,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    cells: usize,
    up: usize,
    rows: usize,
    spec: String,
    sunrise: f64,
    sunset: f64,
    from: f64,
    snowed: f64,
    h: f64,
    t: f64,
    #[serde(rename = "rainT")]
    rain_t: f64,
    flash: f64,
    bolt: bool,
    invert: bool,
    #[serde(rename = "idxFile")]
    idx_file: String,
    #[serde(rename = "rgbaFile")]
    rgba_file: String,
    tint: [[u8; 3]; 5],
    #[serde(rename = "hourLabel24")]
    hour_label_24: String,
    #[serde(rename = "hourLabel12")]
    hour_label_12: String,
    #[serde(rename = "conditionLabel24")]
    condition_label_24: String,
    #[serde(rename = "conditionLabel12")]
    condition_label_12: String,
    #[serde(rename = "tempAtH")]
    temp_at_h: f64,
}

fn make_hourly(spec: &str) -> Vec<HourSpec> {
    match spec {
        "clear" => (0..25)
            .map(|i| HourSpec::new(Some(10.0 + 4.0 * (i as f64 / 4.0).sin()), "clear", None))
            .collect(),
        "partly-cloudy" => (0..25)
            .map(|_| HourSpec::new(Some(14.0), "partly-cloudy", None))
            .collect(),
        "cloudy" => (0..25)
            .map(|_| HourSpec::new(Some(11.0), "cloudy", None))
            .collect(),
        "rain-light" => (0..25)
            .map(|_| HourSpec::new(Some(9.0), "rain", Some(0.35)))
            .collect(),
        "rain-heavy" => (0..25)
            .map(|_| HourSpec::new(Some(8.0), "rain", Some(1.0)))
            .collect(),
        "storm" => (0..25)
            .map(|_| HourSpec::new(Some(18.0), "storm", Some(1.0)))
            .collect(),
        "snow" => (0..25)
            .map(|_| HourSpec::new(Some(-2.0), "snow", Some(0.75)))
            .collect(),
        "wind" => (0..25)
            .map(|_| HourSpec::new(Some(13.0), "wind", Some(1.0)))
            .collect(),
        "fog" => (0..25)
            .map(|_| HourSpec::new(Some(7.0), "fog", Some(1.0)))
            .collect(),
        "mixed-gaps" => (0..25)
            .map(|i| {
                let temp = if i == 0 {
                    None
                } else if i == 5 {
                    Some(f64::NAN)
                } else {
                    Some(5.0 + i as f64 * 0.2)
                };
                match i {
                    5 => HourSpec::new(temp, "storm", Some(0.9)),
                    9 | 11 => HourSpec::new(temp, "rain", Some(0.7)),
                    12 | 13 => HourSpec::new(temp, "snow", Some(0.8)),
                    18 => HourSpec::new(temp, "fog", Some(0.9)),
                    20 => HourSpec::new(temp, "storm", Some(0.8)),
                    _ => HourSpec::new(temp, "clear", None),
                }
            })
            .collect(),
        other => panic!("unknown spec {other}"),
    }
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

#[test]
fn scene_painter_and_words_match_js_zero_byte_diff() {
    let dir = fixtures_dir();
    let manifest: Manifest =
        serde_json::from_slice(&fs::read(dir.join("manifest.json")).expect("manifest.json"))
            .expect("valid manifest");

    assert_eq!(manifest.grid, GRID);

    // 1. Verify all WMO mappings
    for (code_str, expected) in &manifest.wmo {
        let code: i32 = code_str.parse().unwrap();
        let (cond, int) = from_weather_code(code);
        assert_eq!(cond, expected.condition, "WMO {code} condition");
        assert!(
            (int - expected.intensity).abs() < 1e-12,
            "WMO {code} intensity"
        );
    }

    // 2. Verify all 17 pixel icons (day & night colors + ink bucket 3 + DPR sizes)
    assert_eq!(manifest.icons.len(), ICON_NAMES.len());
    for (name, entry) in &manifest.icons {
        let grid = icon_grid(name);
        let mut seen_letters = HashSet::new();
        for row in grid {
            for ch in row.chars() {
                if ch != '.' {
                    seen_letters.insert(ch);
                }
            }
        }
        assert_eq!(
            seen_letters.len(),
            entry.day_colors.len(),
            "icon {name} letters"
        );
        for (ch_s, expected_hex) in &entry.day_colors {
            let ch = ch_s.chars().next().unwrap();
            assert_eq!(
                colour_hex(ch, false).as_deref(),
                Some(expected_hex.as_str()),
                "icon {name} day {ch}"
            );
        }
        for (ch_s, expected_hex) in &entry.night_colors {
            let ch = ch_s.chars().next().unwrap();
            assert_eq!(
                colour_hex(ch, true).as_deref(),
                Some(expected_hex.as_str()),
                "icon {name} night {ch}"
            );
        }
        let ink = ink_icon_grid(name);
        assert_eq!(
            ink.contains(&3),
            entry.ink_svg_has_ink3,
            "icon {name} ink-3"
        );
    }
    for (dpr_s, expected) in &manifest.icon_sizes {
        let dpr: f64 = dpr_s.parse().unwrap();
        assert!(
            (pixel_icon_size(dpr) - expected).abs() < 1e-12,
            "icon size dpr {dpr}"
        );
    }

    // 3. Verify EVERY scene/painter fixture for 0-byte diff!
    let mut failures = Vec::new();
    for (idx_case, case) in manifest.cases.iter().enumerate() {
        let hourly = make_hourly(&case.spec);
        let day = Day::new(
            &hourly,
            DayOptions {
                sunrise: Some(case.sunrise),
                sunset: Some(case.sunset),
                from: case.from,
                snowed: case.snowed,
            },
        );
        let p = palette_at(&day, case.h);
        let mut scene = SceneEngine::new(case.cells, case.up);
        scene.render(
            idx_case as u64,
            &day,
            &p,
            FrameState {
                h: case.h,
                t: case.t,
                rain_t: case.rain_t,
                flash: case.flash,
                bolt: case.bolt,
            },
        );
        let mut painter = Painter::new(case.cells, case.up, case.rows);
        let mut rust_rgba_u32 = Vec::new();
        painter.paint_rgba(
            &day,
            &p,
            case.h,
            &scene.idx,
            case.invert,
            &mut rust_rgba_u32,
        );
        let rust_rgba: Vec<u8> = rust_rgba_u32.iter().flat_map(|v| v.to_le_bytes()).collect();
        let rust_tint = tint_for(&p, case.invert);

        let js_idx = fs::read(dir.join(&case.idx_file)).expect("js idx");
        let js_rgba = fs::read(dir.join(&case.rgba_file)).expect("js rgba");

        assert_eq!(scene.idx.len(), js_idx.len(), "{}: idx len", case.name);
        assert_eq!(rust_rgba.len(), js_rgba.len(), "{}: rgba len", case.name);

        let idx_diffs: Vec<(usize, u8, u8)> = scene
            .idx
            .iter()
            .zip(js_idx.iter())
            .enumerate()
            .filter_map(|(i, (&r, &j))| if r != j { Some((i, r, j)) } else { None })
            .collect();

        let rgba_diffs: usize = rust_rgba
            .iter()
            .zip(js_rgba.iter())
            .filter(|(r, j)| r != j)
            .count();

        let max_ch_delta: u8 = rust_rgba
            .iter()
            .zip(js_rgba.iter())
            .map(|(&r, &j)| r.abs_diff(j))
            .max()
            .unwrap_or(0);

        if !idx_diffs.is_empty() || rgba_diffs != 0 || rust_tint != case.tint {
            let sample = idx_diffs
                .iter()
                .take(5)
                .map(|(i, r, j)| format!("@({},{}): r={r} j={j}", i % case.cells, i / case.cells))
                .collect::<Vec<_>>()
                .join(", ");
            failures.push(format!(
                "{}: idx_diffs={} [{}] rgba_byte_diffs={} max_delta={} tint_match={}",
                case.name,
                idx_diffs.len(),
                sample,
                rgba_diffs,
                max_ch_delta,
                rust_tint == case.tint
            ));
        }

        assert_eq!(
            hour_label(case.h, 24),
            case.hour_label_24,
            "{}: hour24",
            case.name
        );
        assert_eq!(
            hour_label(case.h, 12),
            case.hour_label_12,
            "{}: hour12",
            case.name
        );
        assert_eq!(
            condition_label(&day, case.h, 24),
            case.condition_label_24,
            "{}: cond24",
            case.name
        );
        assert_eq!(
            condition_label(&day, case.h, 12),
            case.condition_label_12,
            "{}: cond12",
            case.name
        );
        let temp_now = day.temp(case.h.clamp(0.0, (day.bars - 1) as f64));
        assert!(
            (temp_now - case.temp_at_h).abs() < 1e-12,
            "{}: tempAtH",
            case.name
        );
    }

    assert!(
        failures.is_empty(),
        "Parity failures ({}/{} cases):\n{}",
        failures.len(),
        manifest.cases.len(),
        failures.join("\n")
    );
    assert_eq!(manifest.cases[0].rows, LAND + manifest.cases[0].up + 50);
}
