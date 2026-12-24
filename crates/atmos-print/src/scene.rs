use std::f64::consts::PI;

use crate::color::Palette;
use crate::day::{fair_at, lamp_at, moon_at, night_at, sun_at, Body, Day};
use crate::land::{build_land, mat, GridGeom, Land, HOUSE_X, HOUSE_Y, K, LAND, SHORE, UNITS};
use crate::math::{clamp, fbm, hash, js_round, lerp, noise, screen, smooth, Mulberry32, BAYER};

const SMOKE: usize = 12;

const BIRDS: [f64; 10] = [70.0, 34.0, 63.0, 31.0, 59.0, 36.0, 52.0, 33.0, 47.0, 38.0];
const WINGS_UP: [isize; 20] = [
    -4, -3, -3, -2, -2, -1, -1, -1, 0, 0, 1, -1, 2, -1, 3, -2, 4, -3, 0, 1,
];
const WINGS_DOWN: [isize; 20] = [
    -4, 2, -3, 1, -2, 0, -1, 0, 0, 0, 1, 0, 2, 0, 3, 1, 4, 2, 0, 1,
];

const BOAT: [&str; 6] = [
    "LL......................RR",
    "LLh....ss......ss.....hhRR",
    ".hhhhhhhhhhhhhhhhhhhhhhhh.",
    "..mmmmmmmmmmmmmmmmmmmmmm..",
    "...hhhhhhhhhhhhhhhhhhhh...",
    "....kkkkkkkkkkkkkkkkkk....",
];

struct Cloud {
    x: f64,
    y: f64,
    drift: f64,
    s: f64,
    seed: i32,
    puffs: Vec<[f64; 3]>,
}

fn build_wide_clouds() -> Vec<Cloud> {
    const BASE: [(f64, f64, f64, f64, i32); 6] = [
        (6.0, 45.0, 5.5, 1.15, 3),
        (62.0, 42.0, 1.6, 0.8, 5),
        (100.0, 51.0, 3.2, 0.9, 9),
        (130.0, 49.0, 5.0, 1.0, 12),
        (-34.0, 43.0, 4.6, 1.0, 21),
        (-74.0, 47.0, 4.0, 0.9, 27),
    ];
    let mut base_clouds = Vec::with_capacity(BASE.len());
    for (x, y, drift, s, seed) in BASE {
        let mut r = Mulberry32::new(seed);
        let n = 7usize;
        let mut puffs = Vec::with_capacity(n + 12);
        let top = 0.3 + r.next() * 0.4;
        for i in 0..n {
            let u = i as f64 / (n - 1) as f64;
            let hump = (1.0 - (u - top).abs() * 2.1).max(0.0);
            let px = (u - 0.5) * 36.0 * s + (r.next() - 0.5) * 3.0;
            let py = -(hump * 5.5 + r.next() * 1.5) * s;
            let pr = (2.4 + hump * 3.6 + r.next() * 2.0) * s;
            puffs.push([px, py, pr]);
        }
        for _ in 0..12 {
            let p = puffs[(r.next() * n as f64).floor() as usize];
            let an = -PI * (0.1 + r.next() * 0.8);
            let pr = p[2] * (0.28 + r.next() * 0.2);
            puffs.push([
                p[0] + libm::cos(an) * p[2] * 0.8,
                p[1] + libm::sin(an) * p[2] * 0.8,
                pr,
            ]);
        }
        base_clouds.push((x, y, drift, s, seed, puffs));
    }
    let mut wide = Vec::with_capacity(base_clouds.len() * 3);
    for off in [-168.0, 0.0, 168.0] {
        for (x, y, drift, s, seed, puffs) in &base_clouds {
            wide.push(Cloud {
                x: *x + off,
                y: *y,
                drift: *drift,
                s: *s,
                seed: *seed,
                puffs: puffs.clone(),
            });
        }
    }
    wide
}

fn build_bolt() -> Vec<(isize, isize, isize)> {
    let mut out = Vec::new();
    let mut line = |p: &[f64], w0: f64, w1: f64| {
        let n = p.len() / 2 - 1;
        for k in 0..n {
            let x0 = p[k * 2] * K as f64;
            let y0 = p[k * 2 + 1] * K as f64;
            let x1 = p[k * 2 + 2] * K as f64;
            let y1 = p[k * 2 + 3] * K as f64;
            let steps = (y1 - y0).abs().max((x1 - x0).abs()).ceil() as usize;
            for j in 0..=steps {
                let f = j as f64 / steps as f64;
                let w = js_round(lerp(w0, w1, (k as f64 + f) / n as f64)) as isize;
                out.push((
                    js_round(lerp(x0, x1, f)) as isize,
                    js_round(lerp(y0, y1, f)) as isize,
                    w.max(1),
                ));
            }
        }
    };
    line(
        &[
            67.0, 12.0, 60.0, 21.0, 58.0, 25.0, 65.0, 25.5, 58.0, 34.0, 54.0, 39.0, 61.0, 39.5,
            54.0, 50.0, 49.0, 57.0,
        ],
        7.0,
        1.0,
    );
    line(&[57.0, 40.0, 66.0, 51.0, 64.0, 51.5, 68.0, 57.0], 3.0, 1.0);
    line(&[60.0, 22.0, 50.0, 30.0, 51.0, 31.0, 43.0, 37.0], 2.0, 1.0);
    out
}

struct Star {
    x: usize,
    y: usize,
    m: f64,
    ph: f64,
}
struct Drop {
    x: f64,
    y: f64,
    v: f64,
    near: bool,
}
struct Ring {
    x: f64,
    y: f64,
    ph: f64,
    per: f64,
}
struct Flake {
    x: f64,
    y: f64,
    v: f64,
    sway: f64,
    size: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct FrameState {
    pub h: f64,
    pub t: f64,
    pub rain_t: f64,
    pub flash: f64,
    pub bolt: bool,
}

pub struct SceneEngine {
    pub geom: GridGeom,
    ux_row: Vec<f64>,
    land: Land,
    wide_clouds: Vec<Cloud>,
    bolt_pts: Vec<(isize, isize, isize)>,
    stars: Vec<Star>,
    drops: Vec<Drop>,
    rings: Vec<Ring>,
    flakes: Vec<Flake>,
    tone: Vec<f32>,
    still: Vec<f32>,
    moved: Vec<f32>,
    mist_lie: Vec<f32>,
    mist_key: Option<(u64, u64)>,
    pub idx: Vec<u8>,
    kept_key: Option<(u64, u64, u64)>,
    kept_t: Option<u64>,
}

impl SceneEngine {
    pub fn new(cells: usize, up: usize) -> Self {
        let geom = GridGeom::new(cells, up);
        let ux_row: Vec<f64> = (0..geom.cw).map(|x| geom.across(x)).collect();
        let land = build_land(geom);
        let wide_clouds = build_wide_clouds();
        let bolt_pts = build_bolt();
        let (stars, drops, rings, flakes) = build_particles(geom);
        let total = geom.cw * geom.sh;
        Self {
            geom,
            ux_row,
            land,
            wide_clouds,
            bolt_pts,
            stars,
            drops,
            rings,
            flakes,
            tone: vec![0.0; total],
            still: vec![0.0; total],
            moved: vec![0.0; total],
            mist_lie: Vec::new(),
            mist_key: None,
            idx: vec![0; total],
            kept_key: None,
            kept_t: None,
        }
    }

    pub fn widen(&mut self, cells: usize, up: usize) {
        if self.geom.cw == cells && self.geom.up == up {
            return;
        }
        let geom = GridGeom::new(cells, up);
        self.ux_row = (0..geom.cw).map(|x| geom.across(x)).collect();
        self.land = build_land(geom);
        let (stars, drops, rings, flakes) = build_particles(geom);
        self.stars = stars;
        self.drops = drops;
        self.rings = rings;
        self.flakes = flakes;
        let total = geom.cw * geom.sh;
        self.tone.resize(total, 0.0);
        self.still.resize(total, 0.0);
        self.moved.resize(total, 0.0);
        self.mist_lie.clear();
        self.mist_key = None;
        self.idx.resize(total, 0);
        self.geom = geom;
        self.kept_key = None;
        self.kept_t = None;
    }

    /// Exact port of `scene.js:render`, filling `self.idx` with ink indices `0..=3`.
    pub fn render(&mut self, day_id: u64, day: &Day, p: &Palette, state: FrameState) {
        let g = self.geom;
        let cw = g.cw;
        let sh = g.sh;
        let water = g.water;
        let up = g.up;
        let x0_g = g.x0;

        let FrameState {
            h,
            t,
            rain_t,
            flash,
            bolt,
        } = state;
        let cap_h = day.solar(h);
        let [top, horizon, curve, gain, lift, haze, glow, halo, cloud, mist_tone, glitter] = p.tone;
        let lv = day.levels(h);
        let sto = lv.storm;
        let rain = lv.rain;
        let snow = lv.snow;
        let wind = lv.wind;
        let fog = lv.fog;

        let snap = |b: Body| Body {
            x: js_round(b.x * K as f64) / K as f64,
            y: js_round(b.y * K as f64) / K as f64,
            up: b.up,
        };
        let sun = snap(sun_at(cap_h));
        let moon = snap(moon_at(cap_h));
        let night = night_at(cap_h);
        let mist = fog.max(
            0.15 * if cap_h > 8.4 {
                smooth(8.4, 24.0, cap_h)
            } else {
                1.0 - smooth(4.6, 6.4, cap_h)
            },
        );
        let murk = fog * smooth(8.4, 9.6, cap_h) * (1.0 - smooth(18.4, 20.0, cap_h));
        let lamp = lamp_at(cap_h, rain.max(snow).max(murk));
        let fair = fair_at(cap_h) * (1.0 - smooth(0.55, 1.0, sto)) * (1.0 - murk);
        let daylight = 1.0 - night;
        let lit = daylight * (1.0 - sto * 0.85) * (1.0 - murk * 0.7);
        let lx = clamp((sun.x - 66.0) / 40.0, -1.0, 1.0);
        let mlx = clamp((moon.x - 66.0) / 40.0, -1.0, 1.0);
        let sun_r = 8.2 + (1.0 - clamp((58.0 - sun.y) / 34.0, 0.0, 1.0)) * 2.4;
        let moon_r = 7.45;
        let sky_on = (1.0 - sto) * (1.0 - murk * 0.8);
        let low = 1.0 - night * 0.62;
        let dim = night.max(smooth(18.3, 19.0, cap_h));
        let settled = day.settled(h);
        let white = settled * (1.0 - night * 0.45);

        let key = (day_id, h.to_bits(), flash.to_bits());
        let same = self.kept_key == Some(key);
        let t_bits = t.to_bits();

        let mat_buf = &self.land.mat;
        let base = &self.land.base;
        let turn = &self.land.turn;
        let bank = &self.land.bank;

        if same && self.kept_t == Some(t_bits) {
            self.tone.copy_from_slice(&self.moved);
        } else {
            if same {
                self.tone.copy_from_slice(&self.still);
            } else {
                for y in 0..water {
                    let uy = g.down(y);
                    let v = clamp((uy - 21.0) / 45.0, 0.0, 1.0);
                    let sky = lerp(top, horizon, libm::pow(v, curve * 0.82));
                    let row_off = y * cw;
                    for x in 0..cw {
                        let ux = g.across(x);
                        let i = row_off + x;
                        let m = mat_buf[i];
                        let b = base[i] as f64;
                        let n = turn[i] as f64;
                        let mut o = sky;

                        if m <= mat::FAR && sun.up && sky_on > 0.0 {
                            let d = libm::hypot(ux - sun.x, uy - sun.y);
                            if d < sun_r {
                                o = lerp(o, 3.2, smooth(0.0, 0.6, sky_on));
                            } else {
                                let ring = libm::exp(-(d - sun_r) / halo)
                                    * glow
                                    * sky_on
                                    * clamp(2.22 - o, 0.0, 1.0);
                                o += ring * smooth(4.0, 26.0, uy + 14.0);
                            }
                        }

                        if m == mat::SKY {
                            if night > 0.02 {
                                let bp = (ux * 0.62 + uy * 1.1 - 78.0) / 13.0;
                                let band = libm::exp(-(bp * bp));
                                o += band
                                    * (fbm(ux / 7.0, uy / 5.0) - 0.28)
                                    * 1.15
                                    * night
                                    * (1.0 - v * 0.6);
                                if moon.up {
                                    let dx = ux - moon.x;
                                    let dy = uy - moon.y;
                                    let d = libm::hypot(dx, dy);
                                    if d < moon_r {
                                        let sea = libm::hypot(dx + 2.2, dy + 1.8) < 2.3
                                            || libm::hypot(dx + 0.2, dy + 3.0) < 1.5
                                            || libm::hypot(dx - 2.6, dy - 1.6) < 1.7
                                            || libm::hypot(dx - 1.6, dy + 3.6) < 1.0
                                            || libm::hypot(dx + 1.6, dy - 3.6) < 0.9
                                            || libm::hypot(dx - 4.6, dy + 1.4) < 0.7;
                                        let face = if sea {
                                            2.05 + (fbm(dx + 20.0, dy + 20.0) - 0.5) * 0.7
                                        } else {
                                            3.2
                                        };
                                        o = lerp(o, face, smooth(0.15, 0.7, night));
                                    } else {
                                        o += libm::exp(-(d - moon_r) / 8.0) * 0.95 * night;
                                    }
                                }
                            }
                        } else if m == mat::FAR {
                            let behind = o.min(2.4);
                            o = (b + n * lx * 0.62 * lit + n * mlx * 0.35 * night) * gain + lift;
                            if b > 2.2 {
                                o = lerp(o, 1.5 * gain, sto * 0.8 * (1.0 - settled));
                            } else {
                                o = o.min(behind - 0.42 - sto * 0.25);
                            }
                            if white > 0.0 {
                                o += white * (0.75 + n * 0.45);
                            }
                            o = lerp(
                                o,
                                lerp(sky, horizon, 0.4),
                                haze * (0.45 + 0.55 * smooth(34.0, 68.0, uy)),
                            );
                        } else if m == mat::MID {
                            o = (b + n * lx * 0.5 * lit) * gain * low + lift * 0.7;
                            o = lerp(o, horizon * 0.8, haze * 0.34);
                            if white > 0.0 {
                                o += white * (0.55 + n * 0.5);
                            }
                        } else if m == mat::NEAR {
                            o = (b + n * lx * 0.45 * lit + lit * 0.12) * gain * low + lift * 0.35;
                            if white > 0.0 {
                                o += white * (1.25 + n * 0.35);
                            }
                        } else if m == mat::TREE {
                            o = b + n * lx * 0.55 * lit + (lit - 0.6) * 0.12;
                            if white > 0.0 {
                                o += white
                                    * if b > 0.4 {
                                        1.9
                                    } else if b > 0.27 {
                                        0.5
                                    } else {
                                        0.0
                                    };
                            }
                        } else if m == mat::WALL {
                            o = lerp(b - lx.max(0.0) * 0.6 * lit - sto * 0.35, 1.0, dim);
                        } else if m == mat::SIDE {
                            o = lerp(b + lx.max(0.0) * 0.5 * lit - sto * 0.35, 0.8, dim);
                        } else if m == mat::GLASS {
                            o = lerp(0.3, 3.2, lamp);
                        } else {
                            o = b * lerp(1.0, 0.6, night);
                            if white > 0.0 && m == mat::ROOF && b > 0.25 {
                                o = lerp(o, if b < 0.36 { 2.25 } else { 2.75 }, white);
                            }
                        }

                        if murk > 0.0 {
                            let deep = if m == mat::SKY {
                                0.62
                            } else if m == mat::FAR {
                                0.86
                            } else if m == mat::MID {
                                0.66
                            } else {
                                0.3
                            };
                            let drifts =
                                0.72 + 0.5 * fbm((ux + (day.from + h) * 5.0) / 16.0, uy / 5.0);
                            o = lerp(
                                o,
                                mist_tone,
                                clamp(murk * deep * drifts * smooth(18.0, 46.0, uy), 0.0, 0.92),
                            );
                        }
                        if flash > 0.0 {
                            o += flash
                                * if m == mat::SKY {
                                    0.9
                                } else {
                                    0.35 + (-n).max(0.0) * 0.9
                                };
                        }
                        self.tone[i] = o as f32;
                    }
                }

                // Fair weather clouds
                if fair > 0.01 {
                    let top_lit = lerp(cloud, cloud - 0.9, sto);
                    for c in &self.wide_clouds {
                        let ox = c.x + (h - 13.0) * c.drift;
                        let x0 = (x0_g + ((ox - 25.0 * c.s) * K as f64).floor() as isize).max(0)
                            as usize;
                        let x1 = (x0_g + ((ox + 25.0 * c.s) * K as f64).ceil() as isize)
                            .min(cw as isize - 1);
                        if x1 < 0 || x0 as isize > x1 {
                            continue;
                        }
                        let x1 = x1 as usize;
                        let y0 = (((c.y - 18.0 * c.s) * K as f64).floor() as isize + up as isize)
                            .max(0) as usize;
                        let y1 = (js_round(c.y * K as f64) as usize + up).min(water - 1);
                        for y in y0..=y1 {
                            let ly = g.down(y) - c.y;
                            let row_off = y * cw;
                            for x in x0..=x1 {
                                let i = row_off + x;
                                if mat_buf[i] != mat::SKY {
                                    continue;
                                }
                                let px = g.across(x) - ox;
                                let mut best = 0.0f64;
                                let mut shade = 0.0f64;
                                for pf in &c.puffs {
                                    let dx = (px - pf[0]) / pf[2];
                                    let dy = (ly - pf[1]) / pf[2];
                                    let q = 1.0 - dx * dx - dy * dy;
                                    if q > best {
                                        best = q;
                                        shade = -dy * 0.62 + dx * lx * 0.55;
                                    }
                                }
                                if best <= 0.0 {
                                    continue;
                                }
                                if fair * (0.35 + (best * 2.2).min(1.0))
                                    < screen(x as i32 + 5, y as i32 + 3)
                                {
                                    continue;
                                }
                                let under = smooth(-5.0 * c.s, 0.5, ly) * lerp(0.95, 0.35, sto);
                                let wisp = (fbm(px / 2.6 + c.seed as f64, ly / 1.5) - 0.5) * 0.7;
                                self.tone[i] =
                                    (clamp(top_lit + shade * 0.75 + wisp - under, 0.0, 3.1)
                                        + flash * 0.6) as f32;
                            }
                        }
                    }
                }

                // Storm bank
                if sto > 0.01 {
                    let s_blend = smooth(0.0, 0.3, sto);
                    for k in 0..3usize {
                        let bot0 = lerp(
                            -18.0 - (k * 4) as f64,
                            if k == 0 {
                                45.0
                            } else if k == 1 {
                                32.0
                            } else {
                                18.0
                            },
                            sto,
                        );
                        let dark = if k == 0 {
                            1.0
                        } else if k == 1 {
                            0.62
                        } else {
                            0.22
                        };
                        let w = if k == 0 {
                            7.2
                        } else if k == 1 {
                            10.5
                        } else {
                            14.0
                        };
                        let drift = (day.from + h) * (3.0 + (k * 3) as f64);
                        for x in 0..cw {
                            let ux = g.across(x);
                            let q = (ux + drift) / w + k as f64 * 1.7;
                            let belly = libm::sin(q + libm::sin(q * 0.37) * 1.2).abs().sqrt()
                                * (3.0 + k as f64 * 1.2);
                            let rag = (noise((ux + drift) / 20.0, 2.0 + k as f64) - 0.5) * 12.0
                                + (noise((ux + drift) / 1.8, 8.0 + k as f64) - 0.5) * 1.6;
                            let bottom = bot0 + belly + rag;
                            let y_lim_f = (water as f64).min(bottom * K as f64 + up as f64);
                            let y_lim = if y_lim_f <= 0.0 {
                                0
                            } else {
                                y_lim_f.ceil() as usize
                            };
                            for y in 0..y_lim {
                                let i = y * cw + x;
                                if mat_buf[i] != mat::SKY {
                                    continue;
                                }
                                let uy = g.down(y);
                                let roll = fbm((ux + drift) / 10.0, uy / 4.0 + (k * 5) as f64);
                                let mut o = dark
                                    + (roll - 0.45) * 0.75
                                    + smooth(9.0, 0.0, bottom - uy) * 0.62;
                                o += flash * (0.5 + roll * 0.9);
                                self.tone[i] = lerp(self.tone[i] as f64, o, s_blend) as f32;
                            }
                        }
                    }

                    // Rain shafts
                    if rain > 0.02 {
                        for y in (42 * K + up)..water {
                            let uy = g.down(y);
                            let row_off = y * cw;
                            for x in 0..cw {
                                let i = row_off + x;
                                if mat_buf[i] != mat::SKY {
                                    continue;
                                }
                                let q = libm::sin(
                                    (g.across(x) + uy * 0.5 + (day.from + h) * 9.0) / 8.5,
                                );
                                if q > 0.1 {
                                    let cur = self.tone[i] as f64;
                                    self.tone[i] =
                                        (cur + (1.95 - cur).min((q - 0.1) * 0.6) * rain) as f32;
                                }
                            }
                        }
                    }
                }

                self.still.copy_from_slice(&self.tone);
            }

            // Stars
            let starry = night * clamp(1.0 - sto * 1.3, 0.0, 1.0) * (1.0 - fog * 0.6);
            if starry > 0.02 {
                for s in &self.stars {
                    if s.y < 25 * K && (s.x < 66 * K || s.x > cw - 46 * K) {
                        continue;
                    }
                    let i = s.y * cw + s.x;
                    if mat_buf[i] != mat::SKY || s.m > starry * 1.15 - 0.1 {
                        continue;
                    }
                    let ux = g.across(s.x);
                    let uy = g.down(s.y);
                    if libm::hypot(ux - moon.x, uy - moon.y) < moon_r + 3.0 {
                        continue;
                    }
                    let twinkle = (s.ph + t / 2.4).rem_euclid(1.0);
                    self.tone[i] = if s.m < 0.22 {
                        3.2
                    } else if twinkle < 0.16 {
                        1.4
                    } else if s.m < 0.6 {
                        2.9
                    } else {
                        2.1
                    };
                    if s.m >= 0.1 {
                        continue;
                    }
                    let arm: isize = if s.m < 0.04 { 2 } else { 1 };
                    for a in 1..=arm {
                        for q in 0..4 {
                            let sx = s.x as isize
                                + if q == 0 {
                                    a
                                } else if q == 1 {
                                    -a
                                } else {
                                    0
                                };
                            let sy = s.y as isize
                                + if q == 2 {
                                    a
                                } else if q == 3 {
                                    -a
                                } else {
                                    0
                                };
                            if sx < 0 || sx >= cw as isize || sy < 0 || sy >= sh as isize {
                                continue;
                            }
                            let j = sy as usize * cw + sx as usize;
                            if mat_buf[j] != mat::SKY {
                                continue;
                            }
                            self.tone[j] = self.tone[j].max(if a < arm { 3.0 } else { 2.0 });
                        }
                    }
                }
            }

            // Birds
            let early = smooth(5.8, 6.8, cap_h) * (1.0 - smooth(8.4, 9.6, cap_h));
            let late = smooth(17.4, 18.4, cap_h) * (1.0 - smooth(20.0, 20.6, cap_h));
            if lit * (1.0 - snow) * (early + late) > 0.4 {
                for n in 0..(BIRDS.len() / 2) {
                    let bx = (BIRDS[n * 2] + t * 16.25).rem_euclid(156.0) - 9.0;
                    let px = x0_g + (bx * K as f64).floor() as isize;
                    let py = js_round(
                        (BIRDS[n * 2 + 1] + libm::sin(t * 2.618 + n as f64) * 1.2) * K as f64,
                    ) as isize
                        + up as isize;
                    let wings = if ((t * 6.0 + n as f64 * 1.7).floor() as i64).rem_euclid(4) < 2 {
                        &WINGS_UP
                    } else {
                        &WINGS_DOWN
                    };
                    for q in (0..wings.len()).step_by(2) {
                        let wx = px + wings[q];
                        let wy = py + wings[q + 1];
                        if wx >= 0 && wx < cw as isize && wy >= 0 && wy < sh as isize {
                            let idx = wy as usize * cw + wx as usize;
                            if mat_buf[idx] == mat::SKY {
                                self.tone[idx] = 0.0;
                            }
                        }
                    }
                }
            }

            // Chimney smoke
            let smoke = clamp(lamp * (1.0 - rain * 0.6) + mist * 0.5, 0.0, 1.0);
            if smoke > 0.05 {
                for n in 0..SMOKE {
                    let a = (n as f64 / SMOKE as f64 + t / 2.4).rem_euclid(1.0);
                    let px = x0_g as f64
                        + (HOUSE_X as f64
                            + 16.2
                            + libm::sin(a * 5.0 + n as f64) * (0.6 + a * 1.5)
                            + a * (7.0 + wind * 14.0))
                            * K as f64;
                    let py = (HOUSE_Y as f64 - 0.6 - a * 17.0 * (1.0 - wind * 0.55)) * K as f64
                        + up as f64;
                    let rad = (0.5 + a * 2.5) * K as f64;
                    let rx0 = (px - rad).floor().max(0.0) as usize;
                    let rx1 = (px + rad).floor().min((cw - 1) as f64) as isize;
                    let ry0 = (py - rad).floor().max(0.0) as usize;
                    let ry1 = (py + rad).floor() as isize;
                    if rx1 < 0 || ry1 < 0 {
                        continue;
                    }
                    let rx1 = rx1 as usize;
                    let ry1 = (ry1 as usize).min(sh - 1);
                    let rad2 = rad * rad;
                    for y in ry0..=ry1 {
                        let dy = y as f64 - py;
                        let row_off = y * cw;
                        for x in rx0..=rx1 {
                            let dx = x as f64 - px;
                            if dx * dx + dy * dy > rad2 {
                                continue;
                            }
                            let i = row_off + x;
                            if mat_buf[i] < mat::WALL {
                                self.tone[i] =
                                    (self.tone[i] as f64 + (1.0 - a) * 0.6 * smoke) as f32;
                            }
                        }
                    }
                }
            }

            // Mist on far shore (`mist_lie` depends only on `(day_id, h)`, never on `t` — cached bit-exact).
            if mist > 0.02 {
                let y_start = 52 * K + up;
                let band_len = (water - y_start) * cw;
                let m_key = (day_id, h.to_bits());
                if self.mist_key != Some(m_key) || self.mist_lie.len() != band_len {
                    self.mist_lie.resize(band_len, -1.0);
                    let drift_x = (day.from + h) * 5.0;
                    for y in y_start..water {
                        let uy = g.down(y);
                        let row_off = y * cw;
                        let m_row = (y - y_start) * cw;
                        let uy_25 = uy / 2.5;
                        for (x, &ux) in self.ux_row.iter().enumerate().take(cw) {
                            let i = row_off + x;
                            if mat_buf[i] > mat::TREE {
                                self.mist_lie[m_row + x] = -1.0;
                                continue;
                            }
                            let sp = (uy - 67.0) / 3.2;
                            let shore = libm::exp(-(sp * sp)) * 0.85;
                            let ap = (uy - 60.0 - libm::sin(ux / 17.0) * 1.5) / 2.0;
                            let above = libm::exp(-(ap * ap)) * 0.5;
                            let nv = 0.55 + 0.6 * fbm((ux + drift_x) / 12.0, uy_25);
                            let lie = (shore + above * smooth(90.0, 40.0, ux)) * nv * mist;
                            self.mist_lie[m_row + x] = clamp(lie, 0.0, 0.9) as f32;
                        }
                    }
                    self.mist_key = Some(m_key);
                }
                for y in y_start..water {
                    let row_off = y * cw;
                    let m_row = (y - y_start) * cw;
                    for (x, &lie) in self.mist_lie[m_row..m_row + cw].iter().enumerate() {
                        if lie >= 0.0 {
                            let i = row_off + x;
                            self.tone[i] = lerp(self.tone[i] as f64, mist_tone, lie as f64) as f32;
                        }
                    }
                }
            }

            // Lake reflections & glints (row-invariant hoisting + horizontal hash cache, 0-byte identical).
            let by_sun = sun.up && daylight > 0.3;
            let light_x = if by_sun { sun.x } else { moon.x };
            let light_k = if by_sun {
                daylight * sky_on * glitter
            } else if moon.up {
                night * 0.95 * (1.0 - sto)
            } else {
                0.0
            };
            let lake_h = (sh - water) as f64;
            let row_shift = ((t * 2.5 + 1e-6).floor() as i64).rem_euclid(24) as f64;
            let t_5235 = t * 5.235;
            let t_2618 = t * 2.618;
            let rain_damp = 1.0 - rain * 0.7;
            let glint_hi = 0.76 - wind * 0.1;
            let flash_lake = flash * 0.5;
            let night_dim = lerp(1.0, 0.6, night);
            let ux_row = &self.ux_row;
            for y in water..sh {
                let n = (y - water) as f64;
                let d = n / K as f64;
                let u = n / lake_h;
                let amp_k = (0.4 + d * 0.085) * (1.0 + wind * 0.9) * K as f64;
                let row = n + row_shift;
                let row_37 = row * 3.7;
                let wob = libm::sin(d * 1.15 + t_5235) * 0.6
                    + libm::sin(d * 0.47 - t_2618 + 1.0) * 0.9
                    + libm::sin(n * 1.9 + t_5235) * 0.45;
                let sy = clamp(
                    water as f64 - 1.0 - js_round(n * 1.55),
                    0.0,
                    (water - 1) as f64,
                ) as usize;
                let sy_off = sy * cw;
                let row_off = y * cw;
                let water_t = lerp(horizon, top, u);
                let water_k = 0.16 + u * 0.14;
                let water_sub = 0.22 + u * 0.2;
                let glint_scale = 5.0 + u * 4.0;
                let ny = n * (0.8 - u * 0.35);
                let yi = ny.floor() as i32;
                let vy = smooth(0.0, 1.0, ny - yi as f64);
                let d_chop1 = d * 0.9 + t_2618;
                let d_chop2 = -d * 0.6 - t_5235;
                let d_glint = d * 2.1 + t_2618;
                let wob_light = wob * 1.2;
                let light_denom = 2.2 + d * 0.4;
                let band_freq = n * (1.9 - u * 0.5) - t_5235;
                let mut cached_xi = i32::MIN;
                let (mut h00, mut h10, mut h01, mut h11) = (0.0, 0.0, 0.0, 0.0);
                for (x, &ux) in ux_row.iter().enumerate().take(cw) {
                    let i = row_off + x;
                    if mat_buf[i] != mat::WATER {
                        self.tone[i] = (base[i] as f64 * night_dim) as f32;
                        continue;
                    }
                    let chop =
                        (ux * 0.33 + d_chop1).sin() * 0.5 + (ux * 0.17 + d_chop2).sin() * 0.5;
                    let sx = clamp(
                        js_round(x as f64 + (wob + chop * 0.9) * amp_k),
                        0.0,
                        (cw - 1) as f64,
                    ) as usize;
                    let mut o = self.tone[sy_off + sx] as f64;
                    o = lerp(o, water_t, water_k) - water_sub;
                    // Horizontal hash cache: `xi` stays unchanged for ~16 consecutive pixels in `x`.
                    let nx = ux / glint_scale + row_37;
                    let xi = nx.floor() as i32;
                    if xi != cached_xi {
                        cached_xi = xi;
                        h00 = hash(xi, yi);
                        h10 = hash(xi + 1, yi);
                        h01 = hash(xi, yi + 1);
                        h11 = hash(xi + 1, yi + 1);
                    }
                    let hu = smooth(0.0, 1.0, nx - xi as f64);
                    let glint = lerp(lerp(h00, h10, hu), lerp(h01, h11, hu), vy)
                        + (d_glint + ux * 0.05).sin() * 0.12;
                    if glint > glint_hi {
                        o += 0.42 * rain_damp;
                    } else if glint < 0.2 {
                        o -= 0.27 * rain_damp;
                    }
                    if light_k > 0.02 {
                        let dx = (ux - light_x + wob_light).abs() / light_denom;
                        if dx < 1.5 {
                            let band = (band_freq + (ux * 0.8 + d).sin() * 1.2).sin();
                            let kk = (1.35 - dx) * light_k;
                            if (band * 0.5 + 0.5) * kk > 0.36 {
                                o = o.max(2.1 + kk * 1.1);
                            }
                        }
                    }
                    self.tone[i] = (o + flash_lake) as f32;
                }
            }

            self.moved.copy_from_slice(&self.tone);
            self.kept_key = Some(key);
            self.kept_t = Some(t_bits);
        }

        // Rain rings on water
        if rain > 0.02 {
            let count = js_round(self.rings.len() as f64 * rain) as usize;
            let cw_u = cw as f64 / K as f64;
            for p in &self.rings[..count.min(self.rings.len())] {
                let val = rain_t / p.per + p.ph;
                let cycle = val.floor();
                let a = val.rem_euclid(1.0);
                let cx = (p.x + cycle * 37.0).rem_euclid(cw_u);
                let near = (p.y - SHORE as f64) / 34.0;
                let rx = (0.8 + a * (2.2 + near * 6.0)) * K as f64;
                let ry = rx * (0.26 + near * 0.1);
                let steps = (rx * 5.0).ceil() as usize;
                for q in 0..steps {
                    let an = (q as f64 / steps as f64) * PI * 2.0;
                    let x = js_round(cx * K as f64 + libm::cos(an) * rx) as isize;
                    let y = js_round(p.y * K as f64 + libm::sin(an) * ry) as isize + up as isize;
                    if x < 0 || x >= cw as isize || y < (water + 2) as isize || y >= sh as isize {
                        continue;
                    }
                    let i = y as usize * cw + x as usize;
                    if mat_buf[i] == mat::WATER {
                        self.tone[i] = self.tone[i].max((3.2 - a * 1.5) as f32);
                    }
                }
                if a < 0.2 {
                    let x = js_round(clamp(cx * K as f64, 1.0, (cw - 2) as f64)) as usize;
                    let y = js_round(p.y * K as f64) as isize + up as isize
                        - if a < 0.1 { 4 } else { 2 };
                    if y >= 0 && (y + 1) < sh as isize {
                        let y = y as usize;
                        self.tone[y * cw + x] = 3.0;
                        self.tone[(y + 1) * cw + x] = 3.0;
                        let sx = if a < 0.1 { x + 1 } else { x - 1 };
                        if sx < cw {
                            self.tone[(y + 1) * cw + sx] = 2.6;
                        }
                    }
                }
            }
        }

        // Rowing boat
        let by = water
            + 8 * K
            + if rain.max(wind) > 0.4 && libm::sin(t * 5.235) > 0.0 {
                1
            } else {
                0
            };
        let bx = x0_g + (51 * K) as isize;
        let wood = lerp(2.9, 1.5, night.max(sto * 0.6)) as f32;
        let lr = lerp(2.6, 1.3, night) as f32;
        for (j, line) in BOAT.iter().enumerate() {
            for (k, ch) in line.bytes().enumerate() {
                let part = match ch {
                    b'h' => wood,
                    b'm' => wood * 0.55,
                    b's' => wood * 0.75,
                    b'k' => 0.2,
                    b'L' | b'R' => lr,
                    _ => continue,
                };
                let x = bx + k as isize;
                let y = by + j;
                if x >= 0 && x < cw as isize && y < sh {
                    self.tone[y * cw + x as usize] = part;
                }
            }
        }
        for j in 0..3usize {
            for k in (4 + j)..(22 - j) {
                let sway =
                    js_round(libm::sin(t * 5.235 + k as f64 * 0.5 + j as f64) * 1.2) as isize;
                let x = bx + k as isize + sway;
                let y = by + 6 + j;
                if (j < 2 || k % 3 != 0) && x >= 0 && x < cw as isize && y < sh {
                    let i = y * cw + x as usize;
                    self.tone[i] = self.tone[i].min(0.5 + j as f32 * 0.3);
                }
            }
        }

        // Tone → 4-ink ordered dither (row-hoisted Bayer lookup).
        let snow_ink: u8 = if night > 0.5 { 2 } else { 3 };
        let settled_9 = settled * 0.9;
        for y in 0..sh {
            let row_off = y * cw;
            let bayer_row = &BAYER[(y & 7) * 8..(y & 7) * 8 + 8];
            for x in 0..cw {
                let i = row_off + x;
                if bank[i] != 0 {
                    if settled > 0.0
                        && y > 0
                        && bank[i - cw] == 0
                        && settled_9 > bayer_row[x & 7] as f64
                    {
                        self.idx[i] = snow_ink;
                    } else {
                        self.idx[i] = 0;
                    }
                    continue;
                }
                let v = clamp(self.tone[i] as f64, 0.0, 3.0);
                // Safe fast truncation: `v` is clamped to `[0.0, 3.0]`, so `v.floor() as u8 == v as u8`.
                let f = v as u8;
                let fr = clamp((v - f as f64 - 0.06) / 0.88, 0.0, 1.0);
                let bump = if fr > bayer_row[x & 7] as f64 {
                    1u8
                } else {
                    0u8
                };
                self.idx[i] = (f + bump).min(3);
            }
        }

        let clear_top = |x: isize| -> isize {
            if x < (66 * K) as isize || x > (cw as isize) - (46 * K) as isize {
                (25 * K) as isize
            } else {
                0
            }
        };

        // Falling rain
        if rain > 0.02 {
            let count = js_round(self.drops.len() as f64 * rain) as usize;
            for p in &self.drops[..count.min(self.drops.len())] {
                let y = (p.y + rain_t * p.v).rem_euclid(sh as f64).floor() as isize;
                let len = if p.near { 11isize } else { 6isize };
                for j in 0..len {
                    let yy = y - j;
                    let xx = js_round(p.x - (14 * K) as f64 - yy as f64 * 0.34) as isize;
                    if yy < clear_top(xx) || yy >= sh as isize - 1 || xx < 0 || xx >= cw as isize {
                        continue;
                    }
                    let i = yy as usize * cw + xx as usize;
                    if bank[i] == 0 {
                        self.idx[i] = (self.idx[i] + if p.near { 2 } else { 1 }).min(3);
                    }
                }
            }
        }

        // Falling snow
        if snow > 0.02 {
            let count = js_round(self.flakes.len() as f64 * snow) as usize;
            for p in &self.flakes[..count.min(self.flakes.len())] {
                let y = (p.y + t * p.v).rem_euclid(sh as f64).floor() as isize;
                let x = js_round(
                    (p.x + libm::sin(t * 1.3 + p.sway) * 5.0 + cw as f64).rem_euclid(cw as f64),
                ) as isize;
                if y < clear_top(x) {
                    continue;
                }
                let size: usize = if p.size > 0.86 {
                    3
                } else if p.size > 0.5 {
                    2
                } else {
                    1
                };
                for j in 0..size {
                    for k in 0..size {
                        if size == 3 && j != 1 && k != 1 {
                            continue;
                        }
                        let yy = y + j as isize;
                        let xx = x + k as isize;
                        if yy >= 0 && yy < sh as isize - 1 && xx >= 0 && xx < cw as isize {
                            self.idx[yy as usize * cw + xx as usize] =
                                if size == 1 { 2 } else { 3 };
                        }
                    }
                }
            }
        }

        // Lightning bolt
        if bolt {
            for &(bx, by, bw) in &self.bolt_pts {
                let yy = by + up as isize;
                if yy < 0 || yy >= sh as isize {
                    continue;
                }
                let row_off = yy as usize * cw;
                for k in 0..bw {
                    let xx = x0_g + bx + k;
                    if xx >= 0 && xx < cw as isize {
                        self.idx[row_off + xx as usize] = 3;
                    }
                }
            }
        }
    }
}

fn build_particles(g: GridGeom) -> (Vec<Star>, Vec<Drop>, Vec<Ring>, Vec<Flake>) {
    let cw = g.cw;
    let sh = g.sh;
    let up = g.up;
    let mut r = Mulberry32::new(77);
    let wide = cw as f64 / (UNITS * K) as f64;
    let tall = sh as f64 / LAND as f64;

    let star_h = (52 * K + up) as f64;
    let star_n = js_round(190.0 * wide * star_h / (52 * K) as f64) as usize;
    let mut stars = Vec::with_capacity(star_n);
    for _ in 0..star_n {
        let x = (r.next() * cw as f64).floor() as usize;
        let y = (r.next() * star_h).floor() as usize;
        let m = r.next();
        let ph = r.next();
        stars.push(Star { x, y, m, ph });
    }

    let drop_n = js_round(400.0 * wide * tall) as usize;
    let mut drops = Vec::with_capacity(drop_n);
    for i in 0..drop_n {
        let x = (i as f64 * 0.61803).rem_euclid(1.0) * (cw + 40 * K) as f64;
        let y = r.next() * sh as f64;
        let v = (74.0 + r.next() * 24.0) * K as f64;
        let near = r.next() > 0.55;
        drops.push(Drop { x, y, v, near });
    }

    let ring_n = js_round(32.0 * wide) as usize;
    let mut rings = Vec::with_capacity(ring_n);
    for i in 0..ring_n {
        let x = 4.0 + (i as f64 * 0.61803).rem_euclid(1.0) * (cw as f64 / K as f64 - 8.0);
        let y = SHORE as f64 + 3.0 + ((i as f64 + r.next()) / ring_n as f64) * 31.0;
        let ph = r.next();
        let per = 0.6 + r.next() * 0.3;
        rings.push(Ring { x, y, ph, per });
    }

    let flake_n = js_round(420.0 * wide * tall) as usize;
    let mut flakes = Vec::with_capacity(flake_n);
    for i in 0..flake_n {
        let x = (i as f64 * 0.61803).rem_euclid(1.0) * cw as f64;
        let y = r.next() * sh as f64;
        let v = (7.0 + r.next() * 9.0) * K as f64;
        #[allow(clippy::approx_constant)]
        let sway = r.next() * 6.28; // Verbatim constant from scene.js for 0-byte parity.
        let size = r.next();
        flakes.push(Flake {
            x,
            y,
            v,
            sway,
            size,
        });
    }

    (stars, drops, rings, flakes)
}
