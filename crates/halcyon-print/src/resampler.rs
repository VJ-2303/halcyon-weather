use crate::math::js_round;

#[derive(Clone, Copy, PartialEq)]
struct Span {
    src_idx: usize,
    w: f64,
}

#[derive(Clone, Copy)]
enum XOp {
    One(usize),
    Two(usize, usize, f64, f64),
    Many(usize, usize),
}

/// Cached resampling plan eliminating per-frame table allocations, specializing 1-tap/2-tap
/// columns (`XOp`) with 32-bit stores, skipping `floor()` via non-negative truncation, and
/// `memcpy`ing duplicate rows verbatim — mathematically bit-identical to the reference
/// analytical 2-step box-integral resampler.
#[derive(Default)]
pub struct Resampler {
    key: Option<(usize, usize, u64)>,
    dst_w: usize,
    dst_h: usize,
    whole: usize,
    exact_integer: bool,
    x_ops: Vec<XOp>,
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

        self.x_ops.clear();
        self.x_weights.clear();
        self.y_offs.clear();
        self.y_weights.clear();
        self.y_same_as_prev.clear();

        if !exact_integer {
            let mw = (src_w * whole) as f64;
            let mh = (src_h * whole) as f64;
            let wf = whole as f64;

            self.x_ops.reserve(dst_w);
            self.x_weights.reserve(dst_w * 2);
            for dx in 0..dst_w {
                let start = self.x_weights.len();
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
                let end = self.x_weights.len();
                let op = match end - start {
                    1 => XOp::One(self.x_weights[start].src_idx),
                    2 => {
                        let a = self.x_weights[start];
                        let b = self.x_weights[start + 1];
                        XOp::Two(a.src_idx, b.src_idx, a.w, b.w)
                    }
                    _ => XOp::Many(start, end),
                };
                self.x_ops.push(op);
            }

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
                let srow = (dy / whole).min(src_h - 1) * src_w;
                let dst_row = &mut out_bytes[drow..drow + row_bytes];
                for (dx, dst_px) in dst_row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let sx = (dx / whole).min(src_w - 1);
                    store_u32::<BGRA>(dst_px, src_rgba[srow + sx]);
                }
            }
            return (dst_w, dst_h);
        }

        let x_ops = &self.x_ops;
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
            let dst_row = &mut out_bytes[drow..drow + row_bytes];
            match ys.len() {
                1 => {
                    let srow = &src_rgba[ys[0].src_idx * src_w..(ys[0].src_idx + 1) * src_w];
                    for (&op, dst_px) in x_ops.iter().zip(dst_row.as_chunks_mut::<4>().0.iter_mut())
                    {
                        match op {
                            XOp::One(sx) => store_u32::<BGRA>(dst_px, srow[sx]),
                            XOp::Two(sx0, sx1, w0, w1) => {
                                let p0 = srow[sx0];
                                let p1 = srow[sx1];
                                if p0 == p1 {
                                    store_u32::<BGRA>(dst_px, p0);
                                } else {
                                    store_blended2::<BGRA>(dst_px, p0, w0, p1, w1);
                                }
                            }
                            XOp::Many(start, end) => {
                                let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
                                for xsp in &x_weights[start..end] {
                                    let wt = xsp.w;
                                    let p = srow[xsp.src_idx];
                                    r += (p & 0xFF) as f64 * wt;
                                    g += ((p >> 8) & 0xFF) as f64 * wt;
                                    b += ((p >> 16) & 0xFF) as f64 * wt;
                                    a += ((p >> 24) & 0xFF) as f64 * wt;
                                }
                                store_rgba::<BGRA>(dst_px, r, g, b, a);
                            }
                        }
                    }
                }
                2 => {
                    let r0 = &src_rgba[ys[0].src_idx * src_w..(ys[0].src_idx + 1) * src_w];
                    let wy0 = ys[0].w;
                    let r1 = &src_rgba[ys[1].src_idx * src_w..(ys[1].src_idx + 1) * src_w];
                    let wy1 = ys[1].w;
                    for (&op, dst_px) in x_ops.iter().zip(dst_row.as_chunks_mut::<4>().0.iter_mut())
                    {
                        match op {
                            XOp::One(sx) => {
                                let p0 = r0[sx];
                                let p1 = r1[sx];
                                if p0 == p1 {
                                    store_u32::<BGRA>(dst_px, p0);
                                } else {
                                    store_blended2::<BGRA>(dst_px, p0, wy0, p1, wy1);
                                }
                            }
                            XOp::Two(sx0, sx1, wx0, wx1) => {
                                let p00 = r0[sx0];
                                let p01 = r0[sx1];
                                let p10 = r1[sx0];
                                let p11 = r1[sx1];
                                // Flat-color fast path: exact same output with ZERO float math!
                                if p00 == p01 && p00 == p10 && p00 == p11 {
                                    store_u32::<BGRA>(dst_px, p00);
                                } else {
                                    let w00 = wy0 * wx0;
                                    let w01 = wy0 * wx1;
                                    let w10 = wy1 * wx0;
                                    let w11 = wy1 * wx1;
                                    let r = (p00 & 0xFF) as f64 * w00
                                        + (p01 & 0xFF) as f64 * w01
                                        + (p10 & 0xFF) as f64 * w10
                                        + (p11 & 0xFF) as f64 * w11;
                                    let g = ((p00 >> 8) & 0xFF) as f64 * w00
                                        + ((p01 >> 8) & 0xFF) as f64 * w01
                                        + ((p10 >> 8) & 0xFF) as f64 * w10
                                        + ((p11 >> 8) & 0xFF) as f64 * w11;
                                    let b = ((p00 >> 16) & 0xFF) as f64 * w00
                                        + ((p01 >> 16) & 0xFF) as f64 * w01
                                        + ((p10 >> 16) & 0xFF) as f64 * w10
                                        + ((p11 >> 16) & 0xFF) as f64 * w11;
                                    let a = ((p00 >> 24) & 0xFF) as f64 * w00
                                        + ((p01 >> 24) & 0xFF) as f64 * w01
                                        + ((p10 >> 24) & 0xFF) as f64 * w10
                                        + ((p11 >> 24) & 0xFF) as f64 * w11;
                                    store_rgba::<BGRA>(dst_px, r, g, b, a);
                                }
                            }
                            XOp::Many(start, end) => {
                                let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
                                for xsp in &x_weights[start..end] {
                                    let wt = wy0 * xsp.w;
                                    let p = r0[xsp.src_idx];
                                    r += (p & 0xFF) as f64 * wt;
                                    g += ((p >> 8) & 0xFF) as f64 * wt;
                                    b += ((p >> 16) & 0xFF) as f64 * wt;
                                    a += ((p >> 24) & 0xFF) as f64 * wt;
                                }
                                for xsp in &x_weights[start..end] {
                                    let wt = wy1 * xsp.w;
                                    let p = r1[xsp.src_idx];
                                    r += (p & 0xFF) as f64 * wt;
                                    g += ((p >> 8) & 0xFF) as f64 * wt;
                                    b += ((p >> 16) & 0xFF) as f64 * wt;
                                    a += ((p >> 24) & 0xFF) as f64 * wt;
                                }
                                store_rgba::<BGRA>(dst_px, r, g, b, a);
                            }
                        }
                    }
                }
                _ => {
                    for (&op, dst_px) in x_ops.iter().zip(dst_row.as_chunks_mut::<4>().0.iter_mut())
                    {
                        let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
                        match op {
                            XOp::One(sx) => {
                                for ysp in ys {
                                    let p = src_rgba[ysp.src_idx * src_w + sx];
                                    let wt = ysp.w;
                                    r += (p & 0xFF) as f64 * wt;
                                    g += ((p >> 8) & 0xFF) as f64 * wt;
                                    b += ((p >> 16) & 0xFF) as f64 * wt;
                                    a += ((p >> 24) & 0xFF) as f64 * wt;
                                }
                            }
                            XOp::Two(sx0, sx1, wx0, wx1) => {
                                for ysp in ys {
                                    let srow =
                                        &src_rgba[ysp.src_idx * src_w..(ysp.src_idx + 1) * src_w];
                                    let yw = ysp.w;
                                    let w0 = yw * wx0;
                                    let p0 = srow[sx0];
                                    r += (p0 & 0xFF) as f64 * w0;
                                    g += ((p0 >> 8) & 0xFF) as f64 * w0;
                                    b += ((p0 >> 16) & 0xFF) as f64 * w0;
                                    a += ((p0 >> 24) & 0xFF) as f64 * w0;
                                    let w1 = yw * wx1;
                                    let p1 = srow[sx1];
                                    r += (p1 & 0xFF) as f64 * w1;
                                    g += ((p1 >> 8) & 0xFF) as f64 * w1;
                                    b += ((p1 >> 16) & 0xFF) as f64 * w1;
                                    a += ((p1 >> 24) & 0xFF) as f64 * w1;
                                }
                            }
                            XOp::Many(start, end) => {
                                for ysp in ys {
                                    let srow =
                                        &src_rgba[ysp.src_idx * src_w..(ysp.src_idx + 1) * src_w];
                                    let yw = ysp.w;
                                    for xsp in &x_weights[start..end] {
                                        let wt = yw * xsp.w;
                                        let p = srow[xsp.src_idx];
                                        r += (p & 0xFF) as f64 * wt;
                                        g += ((p >> 8) & 0xFF) as f64 * wt;
                                        b += ((p >> 16) & 0xFF) as f64 * wt;
                                        a += ((p >> 24) & 0xFF) as f64 * wt;
                                    }
                                }
                            }
                        }
                        store_rgba::<BGRA>(dst_px, r, g, b, a);
                    }
                }
            }
        }
        (dst_w, dst_h)
    }
}

#[inline(always)]
fn store_u32<const BGRA: bool>(dst: &mut [u8; 4], p: u32) {
    let packed = if BGRA {
        (p & 0xFF00_FF00) | ((p & 0x0000_00FF) << 16) | ((p & 0x00FF_0000) >> 16)
    } else {
        p
    };
    *dst = packed.to_le_bytes();
}

#[inline(always)]
fn round_u8(v: f64) -> u8 {
    (v + 0.5).clamp(0.0, 255.0) as u8
}

#[inline(always)]
fn store_blended2<const BGRA: bool>(dst: &mut [u8; 4], p0: u32, w0: f64, p1: u32, w1: f64) {
    let r = (p0 & 0xFF) as f64 * w0 + (p1 & 0xFF) as f64 * w1;
    let g = ((p0 >> 8) & 0xFF) as f64 * w0 + ((p1 >> 8) & 0xFF) as f64 * w1;
    let b = ((p0 >> 16) & 0xFF) as f64 * w0 + ((p1 >> 16) & 0xFF) as f64 * w1;
    let a = ((p0 >> 24) & 0xFF) as f64 * w0 + ((p1 >> 24) & 0xFF) as f64 * w1;
    store_rgba::<BGRA>(dst, r, g, b, a);
}

#[inline(always)]
fn store_rgba<const BGRA: bool>(dst: &mut [u8; 4], r: f64, g: f64, b: f64, a: f64) {
    let rb = round_u8(r);
    let gb = round_u8(g);
    let bb = round_u8(b);
    let ab = round_u8(a);
    *dst = if BGRA {
        [bb, gb, rb, ab]
    } else {
        [rb, gb, bb, ab]
    };
}

/// Non-generic entry points keeping callers on `halcyon-print`'s optimization level.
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
