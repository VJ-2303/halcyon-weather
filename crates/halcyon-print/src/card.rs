use crate::land::LAND;
use crate::math::{clamp, js_round};

pub const CARD: f64 = 276.0;
pub const FOOT: f64 = 50.0;
pub const FOOT_PX: f64 = 118.0;
pub const REACH: f64 = 15.0;
pub const HELD: f64 = 8.0;
pub const WIDEST: f64 = 900.0;
pub const SPRING_DT: f64 = 1.0 / 240.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub cell: f64,
    pub cells: usize,
    pub up: usize,
    pub rows: usize,
    pub scale: f64,
    pub card_foot_px: f64,
    pub days_height_px: f64,
}

/// Computes the scene layout for a window size.
pub fn measure(w: f64, h: f64, dpr: f64) -> Option<Layout> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let land = LAND as f64;
    let cell = (w / CARD).min(h / (land + FOOT)).max(w / WIDEST);
    if cell <= 0.0 || !cell.is_finite() {
        return None;
    }
    let cells = (w / cell - 0.01).ceil().clamp(CARD, WIDEST) as usize;
    let tall = h / cell;
    let foot = (FOOT_PX / cell).min(tall - land).max(FOOT);
    let up = (tall - land - foot).floor().max(0.0) as usize;
    let rows = (up as f64 + land).max(tall).ceil() as usize;
    let scale = cell * dpr.clamp(1.0, 4.0);
    let card_foot_px = (up + LAND) as f64 * cell;
    let days_height_px = (h - card_foot_px).clamp(0.0, 240.0);
    Some(Layout {
        cell,
        cells,
        up,
        rows,
        scale,
        card_foot_px,
        days_height_px,
    })
}

/// How many day columns fit in the day strip.
pub fn fit_days(days_width_px: f64, cell: f64) -> usize {
    let spacing = (26.0 * cell).max(34.0);
    (js_round(days_width_px / spacing) as usize).max(1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpringMode {
    Rest,
    Drag,
    Glide,
}

#[derive(Debug, Clone)]
pub struct SpringState {
    pub h: f64,
    pub v: f64,
    pub target: f64,
    pub mode: SpringMode,
    pub told: isize,
    owed: f64,
}

impl Default for SpringState {
    fn default() -> Self {
        Self {
            h: 0.0,
            v: 0.0,
            target: 0.0,
            mode: SpringMode::Rest,
            told: 0,
            owed: 0.0,
        }
    }
}

#[inline]
fn spring_step(x: f64, v: f64, to: f64, dt: f64, k: f64, c: f64) -> (f64, f64) {
    let speed = v + (-k * (x - to) - c * v) * dt;
    (x + speed * dt, speed)
}

impl SpringState {
    pub fn low(&self, before: bool) -> f64 {
        if before {
            f64::NEG_INFINITY
        } else {
            0.0
        }
    }

    pub fn high(&self, after: bool, bars: usize) -> f64 {
        if after {
            f64::INFINITY
        } else {
            bars.saturating_sub(1) as f64
        }
    }

    /// Advances spring integrator; returns `true` while moving.
    pub fn tick(
        &mut self,
        dt_s: f64,
        before: bool,
        after: bool,
        bars: usize,
        reduced_motion: bool,
    ) -> bool {
        self.owed += dt_s.clamp(0.0, 0.06);
        let held = self.mode == SpringMode::Drag;
        if reduced_motion {
            self.owed = 0.0;
            self.h = clamp(self.target, self.low(before), self.high(after, bars));
            self.v = 0.0;
            if !held {
                self.mode = SpringMode::Rest;
            }
            return false;
        }
        while self.owed >= SPRING_DT {
            self.owed -= SPRING_DT;
            if held {
                let (h, v) = spring_step(self.h, self.v, self.target, SPRING_DT, 3000.0, 105.0);
                self.h = h;
                self.v = v;
            } else if self.mode == SpringMode::Glide {
                let (h, v) = spring_step(self.h, self.v, self.target, SPRING_DT, 130.0, 22.0);
                self.h = h;
                self.v = v;
                if (self.h - self.target).abs() < 0.006 && self.v.abs() < 0.05 {
                    self.h = self.target;
                    self.v = 0.0;
                    self.mode = SpringMode::Rest;
                }
            }
        }
        self.mode != SpringMode::Rest
    }

    /// Returns `Some((new_hour, day_delta))` when crossing midnight.
    pub fn turn(&mut self, before: bool, after: bool, bars: usize) -> Option<(usize, isize)> {
        let by = if self.h >= 24.0 && self.target >= 24.0 && after {
            1
        } else if self.h < 0.0 && self.target < 0.0 && before {
            -1
        } else {
            0
        };
        if by == 0 {
            return None;
        }
        self.h -= by as f64 * 24.0;
        self.target -= by as f64 * 24.0;
        let whole = clamp(js_round(self.target), 0.0, bars.saturating_sub(1) as f64) as isize;
        self.told = whole;
        Some((whole as usize, by))
    }

    pub fn travel(
        &mut self,
        to: f64,
        mode: SpringMode,
        before: bool,
        after: bool,
        bars: usize,
    ) -> usize {
        self.target = if mode == SpringMode::Glide {
            clamp(js_round(to), self.low(before), self.high(after, bars))
        } else {
            to
        };
        self.mode = mode;
        let whole = clamp(js_round(to), 0.0, bars.saturating_sub(1) as f64) as usize;
        self.told = whole as isize;
        whole
    }

    pub fn elastic_drag(from: f64, before: bool, after: bool, bars: usize) -> f64 {
        let lo = if before { f64::NEG_INFINITY } else { 0.0 };
        let hi = if after {
            f64::INFINITY
        } else {
            bars.saturating_sub(1) as f64
        };
        if from < lo {
            from * 0.25
        } else if from > hi {
            hi + (from - hi) * 0.25
        } else {
            from
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LightningOutput {
    pub flash: f64,
    pub bolt: bool,
    pub invert: bool,
    pub since_ms: f64,
}

#[derive(Debug, Clone)]
pub struct LightningState {
    calm_ms: f64,
    struck_ms: f64,
}

impl Default for LightningState {
    fn default() -> Self {
        Self {
            calm_ms: 0.0,
            struck_ms: f64::NEG_INFINITY,
        }
    }
}

impl LightningState {
    /// Advances the lightning state machine.
    pub fn update(
        &mut self,
        now_ms: f64,
        still: bool,
        bolt_level: f64,
        rain_level: f64,
        vel: f64,
    ) -> LightningOutput {
        if still || bolt_level < 0.8 || rain_level <= 0.5 || vel.abs() > 1.5 {
            self.calm_ms = now_ms;
        } else if now_ms - self.calm_ms > 380.0 && now_ms - self.struck_ms > 4600.0 {
            self.struck_ms = now_ms;
        }
        let since = now_ms - self.struck_ms;
        let invert = since < 85.0 || (150.0..270.0).contains(&since);
        let flash = if since < 270.0 {
            0.9
        } else {
            (0.9 * libm::exp((270.0 - since) / 190.0) - 0.02).max(0.0)
        };
        LightningOutput {
            flash,
            bolt: since < 400.0,
            invert,
            since_ms: since,
        }
    }
}

/// Stepped clocks (deterministic time quantization for animation).
#[inline]
pub fn stepped_clocks(seconds: f64, rain_level: f64, reduced_motion: bool) -> (f64, f64) {
    if reduced_motion {
        return (0.0, 0.0);
    }
    let t = (seconds * 12.0 + 0.001).floor() / 12.0;
    let rain_t = if rain_level > 0.02 {
        (seconds * 24.0 + 0.001).floor() / 24.0
    } else {
        0.0
    };
    (t, rain_t)
}
