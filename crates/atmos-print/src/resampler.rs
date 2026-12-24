use crate::math::js_round;

/// Non-generic entry points so callers inherit `atmos-print`'s optimization level.
pub fn resample_print_rgba(
    src_rgba: &[u32],
    src_w: usize,
    src_h: usize,
    scale: f64,
    out_bytes: &mut Vec<u8>,
) -> (usize, usize) {
    resample_print::<false>(src_rgba, src_w, src_h, scale, out_bytes)
}

pub fn resample_print_bgra(
    src_rgba: &[u32],
    src_w: usize,
    src_h: usize,
    scale: f64,
    out_bytes: &mut Vec<u8>,
) -> (usize, usize) {
    resample_print::<true>(src_rgba, src_w, src_h, scale, out_bytes)
}

/// Exact 2-step anti-moiré resampler matching `src/print/print.js`:
/// - When `scale` is within `0.01` of an integer `>= 1`, pure nearest-neighbor integer blit.
/// - Otherwise, exact analytical box-average integral over the virtual `(src_w * whole, src_h * whole)`
///   nearest-upsampled grid (no huge intermediate buffer, zero dropped texels when downscaling < 1,
///   uniform cell edges on fractional widths).
///
/// When `BGRA == true`, emits `[b, g, r, a]` directly for GPUI `RenderImage`.
pub fn resample_print<const BGRA: bool>(
    src_rgba: &[u32],
    src_w: usize,
    src_h: usize,
    scale: f64,
    out_bytes: &mut Vec<u8>,
) -> (usize, usize) {
    let dst_w = js_round(src_w as f64 * scale).max(1.0) as usize;
    let dst_h = js_round(src_h as f64 * scale).max(1.0) as usize;
    out_bytes.resize(dst_w * dst_h * 4, 0);

    let whole = (scale - 0.01).ceil().max(1.0) as usize;
    let exact_integer = (scale - whole as f64).abs() <= 0.01 && scale >= 1.0;

    if exact_integer {
        // Compute destination mapping safely even if dst_w differs by 1px from src_w * whole due to 0.01 tolerance.
        for dy in 0..dst_h {
            let sy = (dy / whole).min(src_h - 1);
            let srow = sy * src_w;
            let drow = dy * dst_w * 4;
            for dx in 0..dst_w {
                let sx = (dx / whole).min(src_w - 1);
                let p = src_rgba[srow + sx];
                let r = (p & 0xFF) as u8;
                let g = ((p >> 8) & 0xFF) as u8;
                let b = ((p >> 16) & 0xFF) as u8;
                let a = ((p >> 24) & 0xFF) as u8;
                let di = drow + dx * 4;
                if BGRA {
                    out_bytes[di] = b;
                    out_bytes[di + 1] = g;
                    out_bytes[di + 2] = r;
                    out_bytes[di + 3] = a;
                } else {
                    out_bytes[di] = r;
                    out_bytes[di + 1] = g;
                    out_bytes[di + 2] = b;
                    out_bytes[di + 3] = a;
                }
            }
        }
        return (dst_w, dst_h);
    }

    // Virtual integer-upsampled grid is (src_w * whole) × (src_h * whole).
    // Each destination pixel covers [dy * mh / dst_h, (dy + 1) * mh / dst_h] vertically
    // and [dx * mw / dst_w, (dx + 1) * mw / dst_w] horizontally in virtual grid units.
    // Dividing by `whole` directly maps virtual edges to source cell coordinates [x0, x1] × [y0, y1]
    // while snapping edges cleanly to 1/whole sub-cell boundaries for identical soft edges.
    let mw = (src_w * whole) as f64;
    let mh = (src_h * whole) as f64;
    let wf = whole as f64;

    // Precompute X coverage spans once per row.
    let mut x_spans: Vec<(usize, usize, f64, f64)> = Vec::with_capacity(dst_w);
    // Actually store exact per-cell weights in compact list? Even simpler & fast:
    // accumulate horizontal cell intervals for every destination x.
    #[derive(Clone, Copy)]
    struct Span {
        src_idx: usize,
        w: f64,
    }
    let mut x_offs = Vec::with_capacity(dst_w + 1);
    let mut x_weights: Vec<Span> = Vec::with_capacity(dst_w * 2);
    x_spans.clear();
    let _ = x_spans;

    for dx in 0..dst_w {
        x_offs.push(x_weights.len());
        let vx0 = dx as f64 * mw / dst_w as f64;
        let vx1 = (dx + 1) as f64 * mw / dst_w as f64;
        let span_len = (vx1 - vx0).max(1e-9);
        let sx0 = (vx0 / wf).floor().max(0.0) as usize;
        let sx1 = ((vx1 / wf).ceil() as usize).min(src_w);
        for sx in sx0..sx1 {
            let cx0 = sx as f64 * wf;
            let cx1 = cx0 + wf;
            let ov = vx1.min(cx1) - vx0.max(cx0);
            if ov > 0.0 {
                x_weights.push(Span {
                    src_idx: sx,
                    w: ov / span_len,
                });
            }
        }
    }
    x_offs.push(x_weights.len());

    let mut y_weights: Vec<Span> = Vec::with_capacity(4);
    for dy in 0..dst_h {
        let vy0 = dy as f64 * mh / dst_h as f64;
        let vy1 = (dy + 1) as f64 * mh / dst_h as f64;
        let span_len = (vy1 - vy0).max(1e-9);
        let sy0 = (vy0 / wf).floor().max(0.0) as usize;
        let sy1 = ((vy1 / wf).ceil() as usize).min(src_h);
        y_weights.clear();
        for sy in sy0..sy1 {
            let cy0 = sy as f64 * wf;
            let cy1 = cy0 + wf;
            let ov = vy1.min(cy1) - vy0.max(cy0);
            if ov > 0.0 {
                y_weights.push(Span {
                    src_idx: sy * src_w,
                    w: ov / span_len,
                });
            }
        }

        let drow = dy * dst_w * 4;
        if y_weights.len() == 1 {
            let row_off = y_weights[0].src_idx;
            for dx in 0..dst_w {
                let start = x_offs[dx];
                let end = x_offs[dx + 1];
                let di = drow + dx * 4;
                if end - start == 1 {
                    let p = src_rgba[row_off + x_weights[start].src_idx];
                    let rb = (p & 0xFF) as u8;
                    let gb = ((p >> 8) & 0xFF) as u8;
                    let bb = ((p >> 16) & 0xFF) as u8;
                    let ab = ((p >> 24) & 0xFF) as u8;
                    if BGRA {
                        out_bytes[di] = bb;
                        out_bytes[di + 1] = gb;
                        out_bytes[di + 2] = rb;
                        out_bytes[di + 3] = ab;
                    } else {
                        out_bytes[di] = rb;
                        out_bytes[di + 1] = gb;
                        out_bytes[di + 2] = bb;
                        out_bytes[di + 3] = ab;
                    }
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
                let rb = js_round(r).clamp(0.0, 255.0) as u8;
                let gb = js_round(g).clamp(0.0, 255.0) as u8;
                let bb = js_round(b).clamp(0.0, 255.0) as u8;
                let ab = js_round(a).clamp(0.0, 255.0) as u8;
                if BGRA {
                    out_bytes[di] = bb;
                    out_bytes[di + 1] = gb;
                    out_bytes[di + 2] = rb;
                    out_bytes[di + 3] = ab;
                } else {
                    out_bytes[di] = rb;
                    out_bytes[di + 1] = gb;
                    out_bytes[di + 2] = bb;
                    out_bytes[di + 3] = ab;
                }
            }
            continue;
        }
        for dx in 0..dst_w {
            let mut r = 0.0;
            let mut g = 0.0;
            let mut b = 0.0;
            let mut a = 0.0;
            let xs = &x_weights[x_offs[dx]..x_offs[dx + 1]];
            for ys in &y_weights {
                let row_off = ys.src_idx;
                let yw = ys.w;
                for xsp in xs {
                    let wt = yw * xsp.w;
                    let p = src_rgba[row_off + xsp.src_idx];
                    r += (p & 0xFF) as f64 * wt;
                    g += ((p >> 8) & 0xFF) as f64 * wt;
                    b += ((p >> 16) & 0xFF) as f64 * wt;
                    a += ((p >> 24) & 0xFF) as f64 * wt;
                }
            }
            let di = drow + dx * 4;
            let rb = js_round(r).clamp(0.0, 255.0) as u8;
            let gb = js_round(g).clamp(0.0, 255.0) as u8;
            let bb = js_round(b).clamp(0.0, 255.0) as u8;
            let ab = js_round(a).clamp(0.0, 255.0) as u8;
            if BGRA {
                out_bytes[di] = bb;
                out_bytes[di + 1] = gb;
                out_bytes[di + 2] = rb;
                out_bytes[di + 3] = ab;
            } else {
                out_bytes[di] = rb;
                out_bytes[di + 1] = gb;
                out_bytes[di + 2] = bb;
                out_bytes[di + 3] = ab;
            }
        }
    }

    (dst_w, dst_h)
}
