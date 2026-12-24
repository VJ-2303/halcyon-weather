#[inline]
pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

#[inline]
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[inline]
pub fn smooth(a: f64, b: f64, v: f64) -> f64 {
    let t = clamp((v - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Exact JavaScript `Math.round(x)`: ties round toward +∞.
#[inline]
pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Exact JavaScript `ToInt32` (`x | 0`).
#[inline]
pub fn js_to_i32(x: f64) -> i32 {
    if !x.is_finite() || x == 0.0 {
        return 0;
    }
    let truncated = x.trunc();
    let modulo = truncated.rem_euclid(4_294_967_296.0);
    modulo as u32 as i32
}

/// Exact 8×8 Bayer ordered dither screen (`scene.js:33–44`).
pub const BAYER: [f32; 64] = {
    let mut out = [0.0f32; 64];
    let mut i = 0;
    while i < 64 {
        let x = i & 7;
        let y = i >> 3;
        let mut v = 0u32;
        let mut bit = 0;
        while bit < 3 {
            let xb = (x >> bit) & 1;
            let yb = (y >> bit) & 1;
            let q = if yb != 0 {
                if xb != 0 {
                    1
                } else {
                    3
                }
            } else if xb != 0 {
                2
            } else {
                0
            };
            v = v * 4 + q;
            bit += 1;
        }
        out[i] = (v as f32 + 0.5) / 64.0;
        i += 1;
    }
    out
};

#[inline]
pub fn screen(x: i32, y: i32) -> f64 {
    BAYER[((y & 7) * 8 + (x & 7)) as usize] as f64
}

/// Exact Mulberry32 PRNG (`scene.js:46–55`).
pub struct Mulberry32 {
    a: i32,
}

impl Mulberry32 {
    pub fn new(seed: i32) -> Self {
        Self { a: seed }
    }

    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.a = self.a.wrapping_add(0x6d2b_79f5u32 as i32);
        let a = self.a;
        let mut t = (a ^ ((a as u32) >> 15) as i32).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ ((t as u32) >> 7) as i32).wrapping_mul(61 | t)) ^ t;
        ((t ^ ((t as u32) >> 14) as i32) as u32) as f64 / 4_294_967_296.0
    }
}

/// Exact 2D hash (`scene.js:56–60`), preserving JS `f64 → |0` semantics.
#[inline]
pub fn hash(x: i32, y: i32) -> f64 {
    let mut h = js_to_i32((x as f64) * 374_761_393.0 + (y as f64) * 668_265_263.0);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4_294_967_296.0
}

#[inline]
pub fn noise(x: f64, y: f64) -> f64 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let u = smooth(0.0, 1.0, x - xi as f64);
    let v = smooth(0.0, 1.0, y - yi as f64);
    lerp(
        lerp(hash(xi, yi), hash(xi + 1, yi), u),
        lerp(hash(xi, yi + 1), hash(xi + 1, yi + 1), u),
        v,
    )
}

#[inline]
pub fn fbm(x: f64, y: f64) -> f64 {
    noise(x, y) * 0.55 + noise(x * 2.1, y * 2.1) * 0.3 + noise(x * 4.3, y * 4.3) * 0.15
}

/// Exact port of `ridge(p)` (`scene.js:76–83`).
#[inline]
pub fn ridge(p: &[f64], x: f64) -> f64 {
    let mut i = 0;
    while i < p.len() - 4 && x > p[i + 2] {
        i += 2;
    }
    let x0 = p[i];
    let x1 = p[i + 2];
    let k = smooth(x0, x1, x) * 0.35 + clamp((x - x0) / (x1 - x0), 0.0, 1.0) * 0.65;
    lerp(p[i + 1], p[i + 3], k)
}

/// Exact port of `keyed(p)` (`scene.js:85–90`).
#[inline]
pub fn keyed(p: &[f64], x: f64) -> f64 {
    let mut i = 0;
    while i < p.len() - 2 {
        if x <= p[i + 2] {
            return lerp(p[i + 1], p[i + 3], smooth(p[i], p[i + 2], x));
        }
        i += 2;
    }
    p[p.len() - 1]
}
