use std::f64::consts::PI;

use crate::color::{
    clear_day_stops, drying_inks, foggy_inks, lab_to_rgb, mix_lab, overcast_inks, snowy_inks,
    wet_inks, InkSet, Palette, Stop,
};
use crate::math::{clamp, keyed, lerp, smooth};

pub const SUNRISE_SOLAR: f64 = 6.0;
pub const SUNSET_SOLAR: f64 = 20.0 + 2.0 / 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levels {
    pub storm: f64,
    pub rain: f64,
    pub bolt: f64,
    pub snow: f64,
    pub fog: f64,
    pub wind: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HourSpec {
    pub temp: Option<f64>,
    pub condition: &'static str,
    pub intensity: Option<f64>,
    pub label: Option<String>,
}

impl HourSpec {
    pub fn new(temp: Option<f64>, condition: &'static str, intensity: Option<f64>) -> Self {
        Self {
            temp,
            condition,
            intensity,
            label: None,
        }
    }

    pub fn from_code(temp: Option<f64>, code: Option<i32>) -> Self {
        let (condition, intensity) = from_weather_code(code.unwrap_or(0));
        Self::new(temp, condition, Some(intensity))
    }
}

#[derive(Debug, Clone)]
pub struct DayOptions {
    pub sunrise: Option<f64>,
    pub sunset: Option<f64>,
    pub from: f64,
    pub snowed: f64,
}

impl Default for DayOptions {
    fn default() -> Self {
        Self {
            sunrise: None,
            sunset: None,
            from: 0.0,
            snowed: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Day {
    pub hours: Vec<HourSpec>,
    pub last: usize,
    pub bars: usize,
    pub sunrise: f64,
    pub sunset: f64,
    pub from: f64,
    pub snowed: f64,
    level_table: Vec<Levels>,
    pub stops: Vec<Stop>,
}

/// Maps a WMO weather code to `(condition, intensity)`; intentionally differs from `condition()` for 56/57/66/67/77.
pub fn from_weather_code(code: i32) -> (&'static str, f64) {
    if code >= 95 {
        return ("storm", if code == 95 { 0.8 } else { 1.0 });
    }
    if code >= 85 {
        return ("snow", if code == 85 { 0.5 } else { 1.0 });
    }
    if code >= 80 {
        return (
            "rain",
            if code == 80 {
                0.5
            } else if code == 81 {
                0.75
            } else {
                1.0
            },
        );
    }
    if code >= 71 {
        return (
            "snow",
            if code == 73 {
                0.7
            } else if code == 75 {
                1.0
            } else {
                0.4
            },
        );
    }
    if code >= 61 {
        return (
            "rain",
            if code == 65 || code == 67 {
                1.0
            } else if code == 63 {
                0.7
            } else {
                0.4
            },
        );
    }
    if code >= 51 {
        return (
            "rain",
            if code == 55 || code == 57 {
                0.4
            } else if code == 53 {
                0.3
            } else {
                0.2
            },
        );
    }
    if code >= 45 {
        return ("fog", 1.0);
    }
    if code == 3 {
        return ("cloudy", 1.0);
    }
    if code == 2 {
        return ("partly-cloudy", 1.0);
    }
    ("clear", 1.0)
}

fn levels_of(hour: &HourSpec) -> Levels {
    let mut v = Levels {
        storm: 0.0,
        rain: 0.0,
        bolt: 0.0,
        snow: 0.0,
        fog: 0.0,
        wind: 0.0,
    };
    let c = hour.condition;
    let default_i = if c == "rain" || c == "snow" {
        0.75
    } else {
        1.0
    };
    let i = clamp(hour.intensity.unwrap_or(default_i), 0.0, 1.0);
    match c {
        "partly-cloudy" => v.storm = 0.18 * i,
        "cloudy" => v.storm = 0.82 * i,
        "rain" => {
            v.storm = lerp(0.75, 1.0, i);
            v.rain = i;
        }
        "storm" => {
            v.storm = 1.0;
            v.rain = i;
            v.bolt = 1.0;
        }
        "snow" => {
            v.storm = lerp(0.6, 0.9, i);
            v.snow = i;
        }
        "fog" => v.fog = i,
        "wind" => {
            v.storm = 0.12 * i;
            v.wind = i;
        }
        _ => {}
    }
    v
}

#[inline]
fn warp(marks: &[[f64; 2]; 4], from: usize, to: usize, v: f64) -> f64 {
    let mut i = 0;
    while i < 2 && v > marks[i + 1][from] {
        i += 1;
    }
    let p = marks[i];
    let q = marks[i + 1];
    p[to] + ((v - p[from]) / (q[from] - p[from])) * (q[to] - p[to])
}

impl Day {
    pub fn new(hourly: &[HourSpec], options: DayOptions) -> Self {
        let mut before = hourly
            .iter()
            .filter_map(|h| h.temp)
            .find(|t| t.is_finite())
            .unwrap_or(0.0);
        let mut hours: Vec<HourSpec> = hourly
            .iter()
            .take(25)
            .map(|h| {
                if let Some(t) = h.temp.filter(|v| v.is_finite()) {
                    before = t;
                }
                HourSpec {
                    temp: Some(before),
                    condition: h.condition,
                    intensity: h.intensity,
                    label: h.label.clone(),
                }
            })
            .collect();
        if hours.is_empty() {
            hours.push(HourSpec::new(Some(0.0), "clear", None));
        }
        let last = hours.len() - 1;
        let bars = 24.min(hours.len());
        let sunrise = clamp(
            options
                .sunrise
                .filter(|v| v.is_finite())
                .unwrap_or(SUNRISE_SOLAR),
            0.5,
            21.0,
        );
        let set_raw = options
            .sunset
            .filter(|v| v.is_finite())
            .unwrap_or(SUNSET_SOLAR);
        let sunset = clamp(
            if set_raw < sunrise {
                set_raw + 24.0
            } else {
                set_raw
            },
            sunrise + 2.0,
            23.5,
        );
        let level_table: Vec<Levels> = hours.iter().map(levels_of).collect();
        let marks = [
            [0.0, 0.0],
            [sunrise, SUNRISE_SOLAR],
            [sunset, SUNSET_SOLAR],
            [24.0, 24.0],
        ];
        let stops = create_stops(&level_table, &marks);
        Self {
            hours,
            last,
            bars,
            sunrise,
            sunset,
            from: options.from,
            snowed: options.snowed,
            level_table,
            stops,
        }
    }

    #[inline]
    fn span(&self, h: f64) -> (usize, usize, f64) {
        let max_a = self.last.saturating_sub(1) as f64;
        let a = clamp(h.floor(), 0.0, max_a) as usize;
        let b = (a + 1).min(self.last);
        let f = clamp(h - a as f64, 0.0, 1.0);
        (a, b, f)
    }

    pub fn temp(&self, h: f64) -> f64 {
        let (a, b, f) = self.span(h);
        lerp(
            self.hours[a].temp.unwrap_or(0.0),
            self.hours[b].temp.unwrap_or(0.0),
            f,
        )
    }

    pub fn levels(&self, h: f64) -> Levels {
        let (a, b, f) = self.span(h);
        let k = smooth(0.25, 1.0, f);
        let la = self.level_table[a];
        let lb = self.level_table[b];
        Levels {
            storm: lerp(la.storm, lb.storm, k),
            rain: lerp(la.rain, lb.rain, k),
            bolt: lerp(la.bolt, lb.bolt, k),
            snow: lerp(la.snow, lb.snow, k),
            fog: lerp(la.fog, lb.fog, k),
            wind: lerp(la.wind, lb.wind, k),
        }
    }

    pub fn settled(&self, h: f64) -> f64 {
        let mut sum = 0.0;
        for (i, l) in self.level_table.iter().enumerate() {
            if l.snow > 0.0 && (i as f64) <= h {
                sum += l.snow * if i == 0 { 1.5 } else { (h - i as f64).min(1.0) };
            }
        }
        clamp(sum / 1.5, 0.0, 1.0).max(self.snowed * (1.0 - smooth(1.0, 6.0, h)))
    }

    #[inline]
    pub fn solar(&self, h: f64) -> f64 {
        let marks = [
            [0.0, 0.0],
            [self.sunrise, SUNRISE_SOLAR],
            [self.sunset, SUNSET_SOLAR],
            [24.0, 24.0],
        ];
        warp(&marks, 0, 1, h)
    }
}

fn levels_at_table(level_table: &[Levels], h: f64) -> Levels {
    let last = level_table.len() - 1;
    let max_a = last.saturating_sub(1) as f64;
    let a = clamp(h.floor(), 0.0, max_a) as usize;
    let b = (a + 1).min(last);
    let f = clamp(h - a as f64, 0.0, 1.0);
    let k = smooth(0.25, 1.0, f);
    let la = level_table[a];
    let lb = level_table[b];
    Levels {
        storm: lerp(la.storm, lb.storm, k),
        rain: lerp(la.rain, lb.rain, k),
        bolt: lerp(la.bolt, lb.bolt, k),
        snow: lerp(la.snow, lb.snow, k),
        fog: lerp(la.fog, lb.fog, k),
        wind: lerp(la.wind, lb.wind, k),
    }
}

fn create_stops(level_table: &[Levels], marks: &[[f64; 2]; 4]) -> Vec<Stop> {
    let solar = |h: f64| warp(marks, 0, 1, h);
    let clock = |cap_h: f64| warp(marks, 1, 0, cap_h);

    let mut stops: Vec<Stop> = clear_day_stops()
        .into_iter()
        .map(|(h, set)| Stop::from_set(set, clock(h)))
        .filter(|s| {
            let cap_h = solar(s.h);
            let edge = (cap_h - 5.6).abs() < 0.05 || (cap_h - 20.3).abs() < 0.05;
            !edge || levels_at_table(level_table, s.h).storm < 0.55
        })
        .collect();

    let cover = |stops: &mut Vec<Stop>, from: f64, to: f64, add: Vec<Stop>| {
        stops.retain(|s| s.h < from || s.h > to || s.h == 0.0 || s.h == 24.0);
        stops.extend(add.into_iter().filter(|s| s.h > 0.1 && s.h < 23.9));
    };

    let by_day = |h: f64| {
        let s = solar(h);
        s > 6.6 && s < 19.6
    };

    let falls: Vec<bool> = level_table
        .iter()
        .enumerate()
        .map(|(h, l)| by_day(h as f64) && l.rain.max(l.snow) > 0.1)
        .collect();

    fn each<F: FnMut(usize, usize)>(on: &[bool], mut done: F) {
        let mut s = 0usize;
        while s < on.len() {
            if !on[s] {
                s += 1;
                continue;
            }
            let mut e = s;
            while on.get(e + 1).copied().unwrap_or(false) || on.get(e + 2).copied().unwrap_or(false)
            {
                e += 1;
            }
            done(s, e);
            s = e + 1;
        }
    }

    let overcast_mask: Vec<bool> = level_table
        .iter()
        .enumerate()
        .map(|(h, l)| {
            let prev = if h > 0 { falls[h - 1] } else { false };
            let cur = falls[h];
            let next = falls.get(h + 1).copied().unwrap_or(false);
            by_day(h as f64) && l.storm > 0.6 && !prev && !cur && !next
        })
        .collect();

    let overcast = overcast_inks();
    each(&overcast_mask, |s, e| {
        let hs = if s == e {
            vec![s as f64]
        } else {
            vec![s as f64, e as f64]
        };
        let add = hs
            .into_iter()
            .map(|h| Stop::from_set(overcast, h))
            .collect();
        cover(&mut stops, s as f64 - 0.7, e as f64 + 0.7, add);
    });

    let foggy_mask: Vec<bool> = level_table
        .iter()
        .enumerate()
        .map(|(h, l)| by_day(h as f64) && solar(h as f64) > 8.6 && l.fog > 0.5)
        .collect();
    let foggy = foggy_inks();
    each(&foggy_mask, |s, e| {
        let hs = if s == e {
            vec![s as f64]
        } else {
            vec![s as f64, e as f64]
        };
        let add = hs.into_iter().map(|h| Stop::from_set(foggy, h)).collect();
        cover(&mut stops, s as f64 - 0.7, e as f64 + 0.7, add);
    });

    let wet = wet_inks();
    let snowy = snowy_inks();
    let drying = drying_inks();
    each(&falls, |s, e| {
        let from = s as f64 - 1.4;
        let to = if e > s {
            e as f64 + 0.5
        } else {
            e as f64 + 1.2
        };
        let is_snow = |h: usize| -> bool {
            let l = level_table.get(h);
            l.map(|x| x.snow).unwrap_or(0.0) > l.map(|x| x.rain).unwrap_or(0.0)
        };
        let kind = |h: usize| -> InkSet {
            if is_snow(h) {
                snowy
            } else {
                wet
            }
        };
        let mut add = Vec::new();
        if by_day(from) {
            add.push(Stop::from_set(overcast, from));
        }
        let end = s.max(e.saturating_sub(1));
        for h in s..=end {
            if h == s || h == end || is_snow(h) != is_snow(h.saturating_sub(1)) {
                add.push(Stop::from_set(kind(h), h as f64));
            }
        }
        if by_day(to) {
            add.push(Stop::from_set(
                if is_snow(end) { overcast } else { drying },
                to,
            ));
        }
        cover(&mut stops, from - 0.3, to + 0.3, add);
    });

    stops.sort_by(|a, b| a.h.partial_cmp(&b.h).unwrap_or(std::cmp::Ordering::Equal));
    let mut deduped: Vec<Stop> = Vec::with_capacity(stops.len());
    for s in stops {
        if let Some(prev) = deduped.last() {
            if s.h - prev.h <= 0.05 {
                continue;
            }
        }
        deduped.push(s);
    }
    deduped
}

pub fn palette_at(day: &Day, h: f64) -> Palette {
    let stops = &day.stops;
    let mut i = 0;
    while i + 2 <= stops.len() && h > stops[i + 1].h {
        i += 1;
    }
    let a = stops[i];
    let b = stops[i + 1];
    let k = (h - a.h) / (b.h - a.h);
    let t = smooth(0.0, 1.0, k);
    let mut mix = [[0u8; 3]; 5];
    for n in 0..5 {
        mix[n] = lab_to_rgb(mix_lab(a.lab[n], b.lab[n], t));
    }
    let mut tone = [0.0; 11];
    for n in 0..11 {
        tone[n] = lerp(a.tone[n], b.tone[n], t);
    }
    Palette {
        a: a.rgb,
        b: b.rgb,
        wave: smooth(0.16, 0.84, k),
        mix,
        tone,
    }
}

const FAIR_KEYS: [f64; 20] = [
    0.0, 0.0, 6.0, 0.2, 8.0, 0.4, 10.0, 0.85, 12.0, 1.0, 14.0, 1.0, 17.0, 0.9, 19.5, 0.75, 21.0,
    0.12, 24.0, 0.0,
];

#[inline]
pub fn fair_at(cap_h: f64) -> f64 {
    keyed(&FAIR_KEYS, cap_h)
}

#[inline]
pub fn night_at(cap_h: f64) -> f64 {
    1.0 - smooth(4.6, 6.4, cap_h) * (1.0 - smooth(19.4, 21.0, cap_h))
}

#[inline]
pub fn lamp_at(cap_h: f64, gloom: f64) -> f64 {
    clamp(
        1.0 - smooth(5.8, 6.6, cap_h) + smooth(0.05, 0.9, gloom) + smooth(18.4, 19.2, cap_h),
        0.0,
        1.0,
    )
}

#[derive(Debug, Clone, Copy)]
pub struct Body {
    pub x: f64,
    pub y: f64,
    pub up: bool,
}

#[inline]
pub fn sun_at(cap_h: f64) -> Body {
    let t = (cap_h - 6.0) / 14.0;
    Body {
        x: lerp(8.0, 90.0, t) + 10.0 * libm::sin(PI * clamp(t, 0.0, 1.0)),
        y: 62.0 - 43.0 * libm::sin(PI * clamp(t, -0.2, 1.2)),
        up: t > -0.1 && t < 1.1,
    }
}

#[inline]
pub fn moon_at(cap_h: f64) -> Body {
    let t = ((if cap_h < 12.0 { cap_h + 24.0 } else { cap_h }) - 18.6) / 11.4;
    Body {
        x: lerp(14.0, 88.0, t),
        y: 64.0 - 40.0 * libm::sin(PI * clamp(t, -0.2, 1.2)),
        up: t > -0.05 && t < 1.05,
    }
}

#[inline]
pub fn light_at(cap_h: f64) -> Body {
    if cap_h > 5.0 && cap_h < 20.6 {
        sun_at(cap_h)
    } else {
        moon_at(cap_h)
    }
}
