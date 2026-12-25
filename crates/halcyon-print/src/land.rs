use crate::math::{clamp, fbm, hash, js_round, lerp, noise, ridge, smooth, Mulberry32};

pub const K: usize = 2;
pub const UNITS: usize = 138;
pub const SHORE: usize = 71;
pub const LAND: usize = 108 * K; // 216
pub const HOUSE_X: usize = 89;
pub const HOUSE_Y: usize = SHORE - 15; // 56
pub const PEAKS: [f64; 2] = [47.0, 119.0];

pub mod mat {
    pub const SKY: u8 = 0;
    pub const FAR: u8 = 1;
    pub const MID: u8 = 2;
    pub const NEAR: u8 = 3;
    pub const TREE: u8 = 4;
    pub const WALL: u8 = 6;
    pub const SIDE: u8 = 7;
    pub const ROOF: u8 = 8;
    pub const GLASS: u8 = 9;
    pub const WOOD: u8 = 10;
    pub const WATER: u8 = 12;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridGeom {
    pub cw: usize,
    pub up: usize,
    pub sh: usize,
    pub water: usize,
    pub x0: isize,
}

impl GridGeom {
    pub fn new(cells: usize, up: usize) -> Self {
        Self {
            cw: cells,
            up,
            sh: LAND + up,
            water: SHORE * K + up,
            x0: ((cells as isize) - (UNITS * K) as isize).div_euclid(2),
        }
    }

    #[inline]
    pub fn unit(cell: f64) -> f64 {
        (cell + 0.5) / K as f64 - 0.5
    }

    #[inline]
    pub fn across(&self, cell: usize) -> f64 {
        Self::unit(cell as f64 - self.x0 as f64)
    }

    #[inline]
    pub fn down(&self, cell: usize) -> f64 {
        Self::unit(cell as f64 - self.up as f64)
    }
}

pub const FAR: &[f64] = &[
    -170.0, 50.0, -142.0, 40.0, -120.0, 49.0, -98.0, 57.0, -76.0, 48.0, -58.0, 42.0, -38.0, 52.0,
    -22.0, 58.0, -10.0, 60.0, 8.0, 59.0, 20.0, 58.0, 28.0, 52.5, 35.0, 44.0, 41.0, 37.5, 47.0,
    31.0, 54.0, 37.0, 61.0, 46.0, 70.0, 53.0, 82.0, 59.0, 94.0, 59.0, 106.0, 52.0, 119.0, 45.0,
    130.0, 50.0, 150.0, 57.0, 172.0, 51.0, 190.0, 41.0, 206.0, 48.0, 228.0, 58.0, 252.0, 46.0,
    280.0, 39.0, 310.0, 52.0,
];

pub const MID: &[f64] = &[
    -170.0, 60.0, -130.0, 55.0, -90.0, 61.0, -50.0, 57.0, -10.0, 58.0, 6.0, 60.5, 20.0, 63.5, 36.0,
    65.0, 52.0, 67.5, 70.0, 67.5, 88.0, 65.0, 104.0, 61.0, 120.0, 56.0, 150.0, 50.0, 180.0, 55.0,
    220.0, 51.0, 260.0, 57.0, 310.0, 50.0,
];

pub const NEAR: &[f64] = &[
    40.0, 90.0, 72.0, 72.5, 82.0, 70.6, 96.0, 69.0, 112.0, 66.0, 124.0, 62.0, 150.0, 57.0, 175.0,
    63.0, 210.0, 59.0, 250.0, 64.0, 310.0, 58.0,
];

pub const PINES: &[f64] = &[
    113.0, 68.0, 17.0, 4.0, 119.0, 67.0, 21.0, 5.0, 126.0, 67.0, 18.0, 4.4, 132.0, 66.0, 24.0, 5.6,
    137.0, 67.0, 19.0, 5.0, 84.0, 70.0, 12.0, 3.0, 80.0, 71.0, 8.0, 2.4, 109.0, 69.0, 11.0, 2.8,
    122.0, 69.0, 12.0, 3.0, 129.0, 70.0, 11.0, 3.0, 116.0, 70.0, 9.0, 2.6, 77.5, 71.0, 5.0, 1.7,
    135.0, 71.0, 10.0, 3.0,
];

pub const SMALL_PINES: &[f64] = &[
    1.0, 69.0, 7.0, 2.0, 5.0, 70.0, 5.0, 1.6, 8.0, 70.0, 3.5, 1.2, 23.5, 70.0, 4.0, 1.3, 26.0,
    70.0, 6.0, 1.8, 30.0, 70.0, 9.0, 2.4, 35.0, 70.0, 7.0, 2.0, 39.0, 70.0, 4.0, 1.4, 41.5, 70.0,
    3.0, 1.0, 58.0, 70.0, 4.0, 1.2, 60.5, 70.0, 3.0, 1.0,
];

fn spires(x: f64, pitch: f64, lo: f64, hi: f64, seed: i32) -> f64 {
    let mut best = 0.0f64;
    let n0 = (x / pitch).floor() as i32;
    for n in (n0 - 1)..=(n0 + 1) {
        let c = (n as f64 + 0.5 + (hash(n, seed) - 0.5) * 0.7) * pitch;
        let ht = lerp(lo, hi, libm::pow(hash(n, seed + 7), 1.6));
        best = best.max(ht * (1.0 - (x - c).abs() / (pitch * 0.85)));
    }
    best
}

pub struct Land {
    pub mat: Vec<u8>,
    pub base: Vec<f32>,
    pub turn: Vec<f32>,
    pub bank: Vec<u8>,
}

fn cottage(i: usize, j: usize) -> Option<(u8, f64)> {
    let a = (i as f64 + 0.5) / 2.0;
    let b = (j as f64 + 0.5) / 2.0;
    if (29..33).contains(&i) && (19..26).contains(&j) {
        return Some((mat::WOOD, if i == 32 && j == 22 { 2.4 } else { 0.5 }));
    }
    if libm::hypot(i as f64 - 9.5, j as f64 - 12.0) < 1.6 {
        return Some((mat::GLASS, 0.4));
    }
    for wx in [7usize, 22, 35] {
        if i >= wx && i < wx + 5 && (18..23).contains(&j) {
            return if i == wx + 2 || j == 20 {
                Some((mat::SIDE, 1.6))
            } else {
                Some((mat::GLASS, 0.4))
            };
        }
    }
    if b >= 13.0 {
        return if a > 0.4 && a < 20.8 {
            Some((mat::ROOF, 0.1))
        } else {
            None
        };
    }
    if b >= 8.0 {
        if a > 1.0 && a < 9.0 {
            return Some((mat::WALL, if j % 3 == 1 { 2.5 } else { 2.85 }));
        }
        if (9.0..20.0).contains(&a) {
            return Some((
                mat::SIDE,
                if j == 16 {
                    1.3
                } else if j % 3 == 1 {
                    1.85
                } else {
                    2.25
                },
            ));
        }
        return None;
    }
    let gable = (b - 1.6) * 0.8 - (a - 5.0).abs();
    if gable > 0.0 {
        return Some(if gable < 1.0 {
            (mat::ROOF, 0.12)
        } else {
            (mat::WALL, 2.75)
        });
    }
    if b >= 2.0 && a >= 5.0 + (b - 1.6) * 0.8 && a < 18.2 + (b - 2.0) * 0.55 {
        if b > 7.4 {
            return Some((mat::ROOF, 0.1));
        }
        if b < 2.6 {
            return Some((mat::ROOF, 1.3));
        }
        if j % 3 == 0 {
            return Some((mat::ROOF, 0.3));
        }
        if (i + ((j / 3) % 2) * 3) % 6 == 0 {
            return Some((mat::ROOF, 0.35));
        }
        return Some((
            mat::ROOF,
            0.82 + (hash((i >> 1) as i32, j as i32) - 0.5) * 0.4,
        ));
    }
    if b < 1.0 && a > 14.5 && a < 18.0 {
        return Some((mat::ROOF, 0.35));
    }
    if b < 4.0 && a > 15.0 && a < 17.5 {
        return Some((
            mat::SIDE,
            (if a < 16.2 { 2.0 } else { 1.2 }) - if j % 3 == 2 { 0.35 } else { 0.0 },
        ));
    }
    None
}

pub fn build_land(g: GridGeom) -> Land {
    let cw = g.cw;
    let sh = g.sh;
    let total = cw * sh;
    let mut mat_buf = vec![0u8; total];
    let mut base = vec![0.0f32; total];
    let mut turn = vec![0.0f32; total];

    let put = |x: isize,
               y: isize,
               m: u8,
               b: f64,
               n: f64,
               mat_buf: &mut [u8],
               base: &mut [f32],
               turn: &mut [f32]| {
        if x < 0 || y < 0 || x >= cw as isize || y >= sh as isize {
            return;
        }
        let i = y as usize * cw + x as usize;
        mat_buf[i] = m;
        base[i] = b as f32;
        turn[i] = n as f32;
    };

    for x in 0..cw {
        let ux = g.across(x);
        let far = ridge(FAR, ux)
            + (noise(ux / 3.2, 7.0) - 0.5) * 3.0
            + (noise(ux / 1.1, 19.0) - 0.5) * 1.3;
        let mid = ridge(MID, ux) - spires(ux, 1.7, 0.6, 3.4, 91);
        let near =
            ridge(NEAR, ux) + (noise(ux / 4.0, 33.0) - 0.5) * 1.4 - spires(ux, 1.3, 0.1, 1.3, 41);
        let slope = (ridge(MID, ux + 3.0) - ridge(MID, ux - 3.0)) / 6.0;

        for y in 0..sh {
            let uy = g.down(y);
            if y >= g.water {
                put(
                    x as isize,
                    y as isize,
                    mat::WATER,
                    1.0,
                    0.0,
                    &mut mat_buf,
                    &mut base,
                    &mut turn,
                );
                continue;
            }
            if uy >= far {
                let d = uy - far;
                let p = if (ux - PEAKS[1]).abs() < (ux - PEAKS[0]).abs() {
                    PEAKS[1]
                } else {
                    PEAKS[0]
                };
                let zig = (noise(uy / 4.5, p) - 0.5) * 13.0
                    + (noise(ux / 7.0, uy / 9.0 + p) - 0.5) * 16.0
                    + (noise(uy / 1.4, p + 3.0) - 0.5) * 2.6;
                let side = clamp((ux - p + zig - d * 0.15) / 1.8, -1.0, 1.0);
                let gully = (fbm(ux / 5.0 + uy / 7.0, uy / 11.0) - 0.5) * 0.8;
                let lean = if ux < p { 0.55 } else { -0.55 };
                let rib = (noise((ux + uy * lean) / 1.25, uy / 6.0 + p) - 0.5) * 0.75;
                let cap = 7.5
                    + (noise(ux / 2.1, 51.0) - 0.5) * 9.0
                    + (noise((ux + uy * lean) / 0.9, 12.0) - 0.5) * 5.0
                    + side * 1.5;
                let snow = p == 47.0 && d < cap;
                let bv = if snow {
                    2.45 + rib * 0.35
                } else {
                    1.5 + d * 0.014 + gully * 0.4 + rib * 0.45
                };
                let nv = side * (if snow { 1.15 } else { 0.75 }) + gully * 0.9 + rib * 0.6;
                put(
                    x as isize,
                    y as isize,
                    mat::FAR,
                    bv,
                    nv,
                    &mut mat_buf,
                    &mut base,
                    &mut turn,
                );
            }
            if uy >= mid {
                let d = uy - mid;
                let tex = (noise(ux / 1.1, uy * 1.1) - 0.5) * 0.7
                    + (noise(ux * 1.7, uy * 1.4) - 0.5) * 0.4
                    + if d < 1.6 { -0.25 } else { 0.0 };
                let face = slope * 1.6 + (fbm(ux / 5.0, uy / 3.0) - 0.5) * 1.7;
                put(
                    x as isize,
                    y as isize,
                    mat::MID,
                    1.1 + clamp(d * 0.03, 0.0, 0.35) + tex * 0.7,
                    clamp(face, -1.0, 1.0),
                    &mut mat_buf,
                    &mut base,
                    &mut turn,
                );
            }
            if uy >= near {
                let d = uy - near;
                let tex = (noise(ux / 1.6, uy / 0.9) - 0.5) * 0.9
                    + (noise(ux * 1.6, uy * 1.6) - 0.5) * 0.4;
                let face = 0.25 + (fbm(ux / 6.0, uy / 3.0 + 9.0) - 0.5) * 1.7;
                put(
                    x as isize,
                    y as isize,
                    mat::NEAR,
                    1.15 - d * 0.035 + tex * 0.6,
                    clamp(face, -1.0, 1.0),
                    &mut mat_buf,
                    &mut base,
                    &mut turn,
                );
            }
            if y >= g.water - 1 && mat_buf[y * cw + x] != mat::SKY {
                let m = mat_buf[y * cw + x];
                put(
                    x as isize,
                    y as isize,
                    m,
                    0.15,
                    0.0,
                    &mut mat_buf,
                    &mut base,
                    &mut turn,
                );
            }
        }
    }

    let mut pine = |ux: f64, foot: f64, uh: f64, uw: f64, dark: f64| {
        let at0 = js_round(ux * K as f64) as i32;
        let px = at0 as isize + g.x0;
        let by = js_round(foot * K as f64) as isize + g.up as isize;
        let h = js_round(uh * K as f64) as isize;
        let w = uw * K as f64;
        let mut r = Mulberry32::new(
            at0.wrapping_mul(131)
                .wrapping_add((h as i32).wrapping_mul(17)),
        );
        let cap_t: isize = if h > 26 { 6 } else { 4 };
        for j in 0..h {
            let t = j as f64 / (h - 1) as f64;
            let tier = (j % cap_t) as f64 / cap_t as f64;
            let reach = (t * 0.8 + tier * 0.27 - 0.03).max(0.0) * w;
            let l = js_round(reach * (0.82 + r.next() * 0.28)) as isize;
            let q = js_round(reach * (0.82 + r.next() * 0.28)) as isize;
            for k in -l..=q {
                let e = if k < 0 {
                    k as f64 / l.max(1) as f64
                } else {
                    k as f64 / q.max(1) as f64
                };
                let droop =
                    (tier * cap_t as f64 - e.abs() * 1.6 + cap_t as f64).rem_euclid(cap_t as f64);
                let b =
                    0.2 - dark + (if droop < 1.2 { 0.34 } else { 0.0 }) + (r.next() - 0.5) * 0.34;
                put(
                    px + k,
                    by - h + j,
                    mat::TREE,
                    b,
                    e,
                    &mut mat_buf,
                    &mut base,
                    &mut turn,
                );
            }
        }
        for j in 0..3isize {
            for k in 0..2isize {
                put(
                    px + k,
                    by + j - 1,
                    mat::TREE,
                    0.0,
                    0.0,
                    &mut mat_buf,
                    &mut base,
                    &mut turn,
                );
            }
        }
    };

    for chunk in PINES.as_chunks::<4>().0 {
        pine(chunk[0], chunk[1], chunk[2], chunk[3], 0.0);
    }
    for chunk in SMALL_PINES.as_chunks::<4>().0 {
        pine(chunk[0], chunk[1], chunk[2], chunk[3], 0.1);
    }

    let mut woods = Mulberry32::new(41);
    let mut u = 141.0;
    while u < 310.0 {
        let foot = 67.0 + woods.next() * 4.0;
        let uh = 9.0 + woods.next() * 15.0;
        let uw = 2.6 + woods.next() * 2.8;
        pine(u, foot, uh, uw, 0.0);
        u += 2.5 + woods.next() * 5.0;
    }
    let mut u = -4.0;
    while u > -170.0 {
        let foot = 69.0 + woods.next() * 1.5;
        let r_h = woods.next();
        let uh = 3.0 + r_h * r_h * 14.0;
        let uw = 1.2 + woods.next() * 2.4;
        pine(u, foot, uh, uw, 0.1);
        u -= 3.0 + woods.next() * 9.0;
    }

    for j in 0..28usize {
        for i in 0..43usize {
            if let Some((m, b)) = cottage(i, j) {
                put(
                    g.x0 + (HOUSE_X * K + i) as isize,
                    (HOUSE_Y * K + g.up + j) as isize,
                    m,
                    b,
                    0.0,
                    &mut mat_buf,
                    &mut base,
                    &mut turn,
                );
            }
        }
    }

    for x in (74 * K)..(90 * K) {
        put(
            g.x0 + x as isize,
            g.water as isize,
            mat::WOOD,
            if x % 4 == 0 { 0.5 } else { 1.6 },
            0.0,
            &mut mat_buf,
            &mut base,
            &mut turn,
        );
        put(
            g.x0 + x as isize,
            (g.water + 1) as isize,
            mat::WOOD,
            0.3,
            0.0,
            &mut mat_buf,
            &mut base,
            &mut turn,
        );
    }
    for u in [74.5f64, 78.0, 81.5, 85.0, 88.5] {
        let rx = g.x0 + js_round(u * K as f64) as isize;
        for j in 2..6isize {
            put(
                rx,
                g.water as isize + j,
                mat::WOOD,
                0.0,
                0.0,
                &mut mat_buf,
                &mut base,
                &mut turn,
            );
        }
    }

    let bank = build_bank(g);
    Land {
        mat: mat_buf,
        base,
        turn,
        bank,
    }
}

fn build_bank(g: GridGeom) -> Vec<u8> {
    let cw = g.cw;
    let sh = g.sh;
    let mut b = vec![0u8; cw * sh];
    let top = |u: f64| {
        105.2 - smooth(40.0, -8.0, u) * 9.0 - smooth(100.0, 150.0, u) * 4.0
            + (noise(u / 5.0, 3.0) - 0.5) * 2.4
            + (noise(u / 1.2, 5.0) - 0.5) * 0.9
    };

    for x in 0..cw {
        let y_start =
            (js_round(top(g.across(x)) * K as f64) as isize + g.up as isize).max(0) as usize;
        for y in y_start..sh {
            b[y * cw + x] = 1;
        }
    }

    let set = |b: &mut [u8], u: isize, y: isize| {
        let x = u + g.x0;
        if x >= 0 && y >= 0 && x < cw as isize && y < sh as isize {
            b[y as usize * cw + x as usize] = 1;
        }
    };

    let reed = |b: &mut [u8], u: f64, uh: f64, lean: f64, thick: f64| -> (isize, isize) {
        let y0 = js_round(top(u) * K as f64) as isize + g.up as isize;
        let h = js_round(uh * K as f64) as isize;
        for j in -1..h {
            let frac = j.max(0) as f64 / h as f64;
            let xx = js_round((u + lean * frac * frac) * K as f64) as isize;
            set(b, xx, y0 - j);
            if (j as f64) < (h as f64) * thick {
                set(b, xx + 1, y0 - j);
            }
        }
        (js_round((u + lean) * K as f64) as isize, y0 - h)
    };

    let mut r = Mulberry32::new(8);
    for _ in 0..64 {
        let u = r.next() * 46.0;
        let uh = 2.5 + r.next() * 7.5;
        let lean = (r.next() - 0.5) * 6.0;
        reed(&mut b, u, uh, lean, 0.45);
    }
    for _ in 0..26 {
        let u = 44.0 + r.next() * 54.0;
        let uh = 0.8 + r.next() * 2.0;
        let lean = (r.next() - 0.5) * 2.0;
        reed(&mut b, u, uh, lean, 0.0);
    }
    for _ in 0..42 {
        let u = 97.0 + r.next() * 41.0;
        let uh = 1.5 + r.next() * 5.5;
        let lean = (r.next() - 0.5) * 5.0;
        reed(&mut b, u, uh, lean, 0.4);
    }
    for _ in 0..150 {
        let u = -4.0 - r.next() * 166.0;
        let uh = 1.5 + r.next() * 6.5;
        let lean = (r.next() - 0.5) * 5.0;
        reed(&mut b, u, uh, lean, 0.45);
    }
    for _ in 0..150 {
        let u = 139.0 + r.next() * 170.0;
        let uh = 1.5 + r.next() * 5.5;
        let lean = (r.next() - 0.5) * 5.0;
        reed(&mut b, u, uh, lean, 0.4);
    }

    const RUSHES: &[f64] = &[
        9.0, 18.0, 2.0, 14.0, 23.0, 3.0, 20.0, 16.0, -2.0, 27.0, 12.0, 2.0, 5.0, 14.0, -1.5, 128.0,
        13.0, -2.0, 133.0, 10.0, 2.0,
    ];
    for chunk in RUSHES.as_chunks::<3>().0 {
        let (tx, ty) = reed(&mut b, chunk[0], chunk[1], chunk[2], 0.6);
        for j in 0..10isize {
            for k in -1..2isize {
                if k == 0 || (j > 0 && j < 9) {
                    set(&mut b, tx + k, ty + j);
                }
            }
        }
        for j in 1..4isize {
            set(&mut b, tx, ty - j);
        }
    }

    b
}
