use crate::color::{Palette, Rgb};
use crate::day::{light_at, Day};
use crate::land::{K, LAND, UNITS};
use crate::math::screen;

/// Little-endian RGBA8 packed into `u32`, matching `print.js:pack`.
#[inline]
pub fn pack(rgb: Rgb) -> u32 {
    0xFF00_0000 | ((rgb[2] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[0] as u32)
}

/// Little-endian BGRA8 packed into `u32`, matching GPUI `RenderImage`.
#[inline]
pub fn pack_bgra(rgb: Rgb) -> u32 {
    0xFF00_0000 | ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[2] as u32)
}

/// Computes the UI tint array (`[ink0, ink1, ink2, ink3, sky]`) matching `card.js:146–149`.
#[inline]
pub fn tint_for(p: &Palette, invert: bool) -> [Rgb; 5] {
    let sky = if p.tone[0] < 0.5 { 0 } else { 1 };
    if invert {
        [p.mix[3], p.mix[2], p.mix[1], p.mix[0], p.mix[3 - sky]]
    } else {
        [p.mix[0], p.mix[1], p.mix[2], p.mix[3], p.mix[sky]]
    }
}

pub struct Painter {
    cw: usize,
    up: usize,
    rows: usize,
    x0: isize,
    front: Vec<u8>,
    front_key: Option<(u64, u64, u64)>,
}

impl Painter {
    pub fn new(cells: usize, up: usize, rows: usize) -> Self {
        let x0 = (cells as isize - (UNITS * K) as isize).div_euclid(2);
        Self {
            cw: cells,
            up,
            rows,
            x0,
            front: vec![0; cells * rows],
            front_key: None,
        }
    }

    pub fn resize(&mut self, cells: usize, up: usize, rows: usize) {
        if self.cw == cells && self.up == up && self.rows == rows {
            return;
        }
        self.cw = cells;
        self.up = up;
        self.rows = rows;
        self.x0 = (cells as isize - (UNITS * K) as isize).div_euclid(2);
        self.front.resize(cells * rows, 0);
        self.front_key = None;
    }

    /// Exact port of `painter.js:paint` writing packed RGBA `u32` (for 0-byte parity with `print.js`).
    pub fn paint_rgba(
        &mut self,
        day: &Day,
        p: &Palette,
        h: f64,
        idx: &[u8],
        invert: bool,
        out_px: &mut Vec<u32>,
    ) {
        let cw = self.cw;
        let rows = self.rows;
        let total = cw * rows;
        out_px.resize(total, 0);

        let light = light_at(day.solar(h));
        let lx = self.x0 as f64 + light.x * K as f64;
        let ly = light.y * K as f64 + self.up as f64;
        let low = (1.0f64).min((LAND as f64 * 1.4) / rows as f64) * 1.1;
        let reach = p.wave * 1.4;
        let narrow = (UNITS * K) as f64 / cw as f64;

        let whole = if p.wave <= 0.0 {
            Some(0)
        } else if p.wave >= 1.0 {
            Some(1)
        } else {
            None
        };

        let mut a = [pack(p.a[0]), pack(p.a[1]), pack(p.a[2]), pack(p.a[3])];
        let mut b = [pack(p.b[0]), pack(p.b[1]), pack(p.b[2]), pack(p.b[3])];
        // The darkest fades instead: the ground under the days stays one solid colour.
        let base_ink = pack(p.mix[0]);
        a[0] = base_ink;
        b[0] = base_ink;

        if whole.is_none() {
            let key = (p.wave.to_bits(), lx.to_bits(), ly.to_bits());
            if self.front_key != Some(key) {
                self.front_key = Some(key);
                let denom = (170 * K) as f64;
                for y in 0..rows {
                    let dy = (y as f64 - ly) * low;
                    let row_off = y * cw;
                    for x in 0..cw {
                        let dx = (x as f64 - lx) * narrow;
                        let dist = (dx * dx + dy * dy).sqrt();
                        self.front[row_off + x] = if reach - dist / denom
                            > screen((x >> 1) as i32, (y >> 1) as i32) * 0.4
                        {
                            1
                        } else {
                            0
                        };
                    }
                }
            }
        }

        let drawn = idx.len();
        match whole {
            Some(0) => {
                for (i, dst) in out_px.iter_mut().enumerate() {
                    let k = if i < drawn { idx[i] } else { 0 };
                    let pick = if invert { 3 - k } else { k } as usize;
                    *dst = a[pick];
                }
            }
            Some(_) => {
                for (i, dst) in out_px.iter_mut().enumerate() {
                    let k = if i < drawn { idx[i] } else { 0 };
                    let pick = if invert { 3 - k } else { k } as usize;
                    *dst = b[pick];
                }
            }
            None => {
                for (i, dst) in out_px.iter_mut().enumerate() {
                    let k = if i < drawn { idx[i] } else { 0 };
                    let pick = if invert { 3 - k } else { k } as usize;
                    *dst = if self.front[i] != 0 { b[pick] } else { a[pick] };
                }
            }
        }
    }
}
