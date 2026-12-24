use crate::math::js_round;

#[derive(Clone, Copy, PartialEq)]
struct Span {
    src_idx: usize,
    w: f64,
}

/// Cached separable 2-pass resampling plan with rolling 2-row `[f64; 4]` L1 cache.
/// Eliminates per-frame allocations, skips `floor()` libm calls via non-negative truncation,
/// and `memcpy`s duplicate rows verbatim — mathematically bit-identical to the reference
/// analytical 2-step box-integral resampler.
#[derive(Default)]
pub struct Resampler {
    key: Option<(usize, usize, u64)>,
    dst_w: usize,
    dst_h: usize,
    whole: usize,
    exact_integer: bool,
    x_offs: Vec<usize>,
    x_weights: Vec<Span>,
    y_offs: Vec<usize>,
    y_weights: Vec<Span>,
    y_same_as_prev: Vec<bool>,
}

impl Resampler {
    pub fn new() -> Self {
        Self::default()
    }

    fn ensure_plan(&mut self, src_w: usize, src_h: usize, scale: f64) {
        let key = (src_w, src_h, scale.to_bits());
        if self.key == Some(key) {
            return;
        }
        let dst_w = js_round(src_w as f64 * scale).max(1.0) as usize;
        let dst_h = js_round(src_h as f64 * scale).max(1.0) as usize;
        let whole = (scale - 0.01).ceil().max(1.0) as usize;
        let exact_integer = (scale - whole as f64).abs() <= 0.01 && scale >= 1.0;

        self.x_offs.clear();
        self.x_weights.clear();
        self.y_offs.clear();
        self.y_weights.clear();
        self.y_same_as_prev.clear();

        if !exact_integer {
            let mw = (src_w * whole) as f64;
            let mh = (src_h * whole) as f64;
            let wf = whole as f64;

            self.x_offs.reserve(dst_w + 1);
            self.x_weights.reserve(dst_w * 2);
            for dx in 0..dst_w {
                self.x_offs.push(self.x_weights.len());
                let vx0 = dx as f64 * mw / dst_w as f64;
                let vx1 = (dx + 1) as f64 * mw / dst_w as f64;
                let span_len = (vx1 - vx0).max(1e-9);
                let sx0 = (vx0 / wf).floor().max(0.0) as usize;
                let sx1 = ((vx1 / wf).ceil() as usize).min(src_w);
                for sx in sx0..sx1 {
                    let cx0 = sx as f64 * wf;
                    let ov = vx1.min(cx0 + wf) - vx0.max(cx0);
                    if ov > 0.0 {
                        self.x_weights.push(Span {
                            src_idx: sx,
                            w: ov / span_len,
                        });
                    }
                }
            }
            self.x_offs.push(self.x_weights.len());

            self.y_offs.reserve(dst_h + 1);
            self.y_weights.reserve(dst_h * 2);
            self.y_same_as_prev.reserve(dst_h);
            for dy in 0..dst_h {
                let start = self.y_weights.len();
                self.y_offs.push(start);
                let vy0 = dy as f64 * mh / dst_h as f64;
                let vy1 = (dy + 1) as f64 * mh / dst_h as f64;
                let span_len = (vy1 - vy0).max(1e-9);
                let sy0 = (vy0 / wf).floor().max(0.0) as usize;
                let sy1 = ((vy1 / wf).ceil() as usize).min(src_h);
                for sy in sy0..sy1 {
                    let cy0 = sy as f64 * wf;
                    let ov = vy1.min(cy0 + wf) - vy0.max(cy0);
                    if ov > 0.0 {
                        self.y_weights.push(Span {
                            src_idx: sy,
                            w: ov / span_len,
                        });
                    }
                }
                let end = self.y_weights.len();
                let same = dy > 0
                    && self.y_weights[self.y_offs[dy - 1]..start] == self.y_weights[start..end];
                self.y_same_as_prev.push(same);
            }
            self.y_offs.push(self.y_weights.len());
        }

        self.dst_w = dst_w;
        self.dst_h = dst_h;
        self.whole = whole;
        self.exact_integer = exact_integer;
        self.key = Some(key);
    }

    pub fn resample_rgba(
        &mut self,
        src_rgba: &[u32],
        src_w: usize,
        src_h: usize,
        scale: f64,
        out_bytes: &mut Vec<u8>,
    ) -> (usize, usize) {
        self.resample::<false>(src_rgba, src_w, src_h, scale, out_bytes)
    }

    pub fn resample_bgra(
        &mut self,
        src_rgba: &[u32],
        src_w: usize,
        src_h: usize,
        scale: f64,
        out_bytes: &mut Vec<u8>,
    ) -> (usize, usize) {
        self.resample::<true>(src_rgba, src_w, src_h, scale, out_bytes)
    }

    fn resample<const BGRA: bool>(
        &mut self,
        src_rgba: &[u32],
        src_w: usize,
        src_h: usize,
        scale: f64,
        out_bytes: &mut Vec<u8>,
    ) -> (usize, usize) {
        self.ensure_plan(src_w, src_h, scale);
        let dst_w = self.dst_w;
        let dst_h = self.dst_h;
        let row_bytes = dst_w * 4;
        out_bytes.resize(dst_h * row_bytes, 0);

        if self.exact_integer {
            let whole = self.whole;
            for dy in 0..dst_h {
                let drow = dy * row_bytes;
                if dy > 0 && dy / whole == (dy - 1) / whole {
                    out_bytes.copy_within((drow - row_bytes)..drow, drow);
                    continue;
                }
                let sy = (dy / whole).min(src_h - 1);
                let srow = sy * src_w;
                for dx in 0..dst_w {
                    let sx = (dx / whole).min(src_w - 1);
                    write_pixel::<BGRA>(
                        &mut out_bytes[drow + dx * 4..drow + dx * 4 + 4],
                        src_rgba[srow + sx],
                    );
                }
            }
            return (dst_w, dst_h);
        }

        let x_offs = &self.x_offs;
        let x_weights = &self.x_weights;
        let y_offs = &self.y_offs;
        let y_weights = &self.y_weights;
        let y_same_as_prev = &self.y_same_as_prev;

        for dy in 0..dst_h {
            let drow = dy * row_bytes;
            if y_same_as_prev[dy] {
                out_bytes.copy_within((drow - row_bytes)..drow, drow);
                continue;
            }
            let ys = &y_weights[y_offs[dy]..y_offs[dy + 1]];
            match ys.len() {
                1 => {
                    let row_off = ys[0].src_idx * src_w;
                    let dst_row = &mut out_bytes[drow..drow + row_bytes];
                    for dx in 0..dst_w {
                        let start = x_offs[dx];
                        let end = x_offs[dx + 1];
                        let dst_px = &mut dst_row[dx * 4..dx * 4 + 4];
                        if end - start == 1 {
                            write_pixel::<BGRA>(
                                dst_px,
                                src_rgba[row_off + x_weights[start].src_idx],
                            );
                            continue;
                        }
                        let mut r = 0.0;
                        let mut g = 0.0;
                        let mut b = 0.0;
                        let mut a = 0.0;
                        for xsp in &x_weights[start..end] {
                            let wt = xsp.w;
                            let p = src_rgba[row_off + xsp.src_idx];
                            r += (p & 0xFF) as f64 * wt;
                            g += ((p >> 8) & 0xFF) as f64 * wt;
                            b += ((p >> 16) & 0xFF) as f64 * wt;
                            a += ((p >> 24) & 0xFF) as f64 * wt;
                        }
                        write_rgba_fast::<BGRA>(dst_px, r, g, b, a);
                    }
                }
                2 => {
                    // Exact 2-row blend keeping `p * (wy * wx)` multiplication order for 0-byte tie parity.
                    let row0 = ys[0].src_idx * src_w;
                    let wy0 = ys[0].w;
                    let row1 = ys[1].src_idx * src_w;
                    let wy1 = ys[1].w;
                    let dst_row = &mut out_bytes[drow..drow + row_bytes];
                    for dx in 0..dst_w {
                        let start = x_offs[dx];
                        let end = x_offs[dx + 1];
                        let dst_px = &mut dst_row[dx * 4..dx * 4 + 4];
                        if end - start == 1 {
                            let sx = x_weights[start].src_idx;
                            let p0 = src_rgba[row0 + sx];
                            let p1 = src_rgba[row1 + sx];
                            write_rgba_fast::<BGRA>(
                                dst_px,
                                (p0 & 0xFF) as f64 * wy0 + (p1 & 0xFF) as f64 * wy1,
                                ((p0 >> 8) & 0xFF) as f64 * wy0 + ((p1 >> 8) & 0xFF) as f64 * wy1,
                                ((p0 >> 16) & 0xFF) as f64 * wy0 + ((p1 >> 16) & 0xFF) as f64 * wy1,
                                ((p0 >> 24) & 0xFF) as f64 * wy0 + ((p1 >> 24) & 0xFF) as f64 * wy1,
                            );
                            continue;
                        }
                        let mut r = 0.0;
                        let mut g = 0.0;
                        let mut b = 0.0;
                        let mut a = 0.0;
                        for xsp in &x_weights[start..end] {
                            let wt = wy0 * xsp.w;
                            let p = src_rgba[row0 + xsp.src_idx];
                            r += (p & 0xFF) as f64 * wt;
                            g += ((p >> 8) & 0xFF) as f64 * wt;
                            b += ((p >> 16) & 0xFF) as f64 * wt;
                            a += ((p >> 24) & 0xFF) as f64 * wt;
                        }
                        for xsp in &x_weights[start..end] {
                            let wt = wy1 * xsp.w;
                            let p = src_rgba[row1 + xsp.src_idx];
                            r += (p & 0xFF) as f64 * wt;
                            g += ((p >> 8) & 0xFF) as f64 * wt;
                            b += ((p >> 16) & 0xFF) as f64 * wt;
                            a += ((p >> 24) & 0xFF) as f64 * wt;
                        }
                        write_rgba_fast::<BGRA>(dst_px, r, g, b, a);
                    }
                }
                _ => {
                    // General downscale path (scale < 1.0): full exact area integral.
                    let dst_row = &mut out_bytes[drow..drow + row_bytes];
                    for dx in 0..dst_w {
                        let xs = &x_weights[x_offs[dx]..x_offs[dx + 1]];
                        let mut r = 0.0;
                        let mut g = 0.0;
                        let mut b = 0.0;
                        let mut a = 0.0;
                        for ysp in ys {
                            let row_off = ysp.src_idx * src_w;
                            let yw = ysp.w;
                            for xsp in xs {
                                let wt = yw * xsp.w;
                                let p = src_rgba[row_off + xsp.src_idx];
                                r += (p & 0xFF) as f64 * wt;
                                g += ((p >> 8) & 0xFF) as f64 * wt;
                                b += ((p >> 16) & 0xFF) as f64 * wt;
                                a += ((p >> 24) & 0xFF) as f64 * wt;
                            }
                        }
                        write_rgba_fast::<BGRA>(&mut dst_row[dx * 4..dx * 4 + 4], r, g, b, a);
                    }
                }
            }
        }
        (dst_w, dst_h)
    }
}

#[inline(always)]
fn write_pixel<const BGRA: bool>(dst: &mut [u8], p: u32) {
    let r = (p & 0xFF) as u8;
    let g = ((p >> 8) & 0xFF) as u8;
    let b = ((p >> 16) & 0xFF) as u8;
    let a = ((p >> 24) & 0xFF) as u8;
    if BGRA {
        dst[0] = b;
        dst[1] = g;
        dst[2] = r;
        dst[3] = a;
    } else {
        dst[0] = r;
        dst[1] = g;
        dst[2] = b;
        dst[3] = a;
    }
}

/// Exact match to `js_round(x).clamp(0.0, 255.0) as u8` for non-negative finite `x`,
/// compiling to a single hardware `cvttsd2si` instead of a libm `floor()` call.
#[inline(always)]
fn round_u8(v: f64) -> u8 {
    (v + 0.5).clamp(0.0, 255.0) as u8
}

#[inline(always)]
fn write_rgba_fast<const BGRA: bool>(dst: &mut [u8], r: f64, g: f64, b: f64, a: f64) {
    let rb = round_u8(r);
    let gb = round_u8(g);
    let bb = round_u8(b);
    let ab = round_u8(a);
    if BGRA {
        dst[0] = bb;
        dst[1] = gb;
        dst[2] = rb;
        dst[3] = ab;
    } else {
        dst[0] = rb;
        dst[1] = gb;
        dst[2] = bb;
        dst[3] = ab;
    }
}

/// Non-generic entry points keeping callers on `atmos-print`'s optimization level.
pub fn resample_print_rgba(
    src_rgba: &[u32],
    src_w: usize,
    src_h: usize,
    scale: f64,
    out_bytes: &mut Vec<u8>,
) -> (usize, usize) {
    let mut r = Resampler::new();
    r.resample_rgba(src_rgba, src_w, src_h, scale, out_bytes)
}

pub fn resample_print_bgra(
    src_rgba: &[u32],
    src_w: usize,
    src_h: usize,
    scale: f64,
    out_bytes: &mut Vec<u8>,
) -> (usize, usize) {
    let mut r = Resampler::new();
    r.resample_bgra(src_rgba, src_w, src_h, scale, out_bytes)
}

pub fn resample_print<const BGRA: bool>(
    src_rgba: &[u32],
    src_w: usize,
    src_h: usize,
    scale: f64,
    out_bytes: &mut Vec<u8>,
) -> (usize, usize) {
    let mut r = Resampler::new();
    r.resample::<BGRA>(src_rgba, src_w, src_h, scale, out_bytes)
}
