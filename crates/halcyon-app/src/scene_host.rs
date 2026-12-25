use std::sync::Arc;
use std::time::Instant;

use halcyon_print::math::js_round;
use halcyon_print::{
    condition_label, hour_label, measure, palette_at, stepped_clocks, tint_for, Day, FrameState,
    Layout, LightningState, Painter, Resampler, Rgb, SceneEngine, SpringMode, SpringState,
};
use gpui_kit::{RenderImage, Window};
use image::{Frame, ImageBuffer, Rgba};
use smallvec::SmallVec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DrawnSign {
    day_id: u64,
    h_bits: u64,
    t_bits: u64,
    rain_t_bits: u64,
    flash_bits: u64,
    bolt: bool,
    invert: bool,
    cells: usize,
    up: usize,
    rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LabelKey {
    day_id: u64,
    hour_rounded: i64,
    clock: u8,
    location: String,
}

#[derive(Debug, Clone, Default)]
pub struct CardLabels {
    pub line_txt: String,
    pub like_txt: String,
    pub temp_txt: String,
}

pub struct StepResult {
    pub needs_raf: bool,
    pub rain_level: f64,
    pub turn_event: Option<(usize, isize)>,
}

/// Owns all rendering buffers, cached resampling plan, springs, lightning, and text caches.
/// Zero per-frame allocation of the BGRA pixel buffer via `Vec` pooling.
pub struct SceneHost {
    pub layout: Option<Layout>,
    pub stage_size: (f32, f32),
    pub dpr: f32,
    pub day_id: u64,
    pub day_key: String,
    pub day: Option<Day>,
    pub day_before: bool,
    pub day_after: bool,
    pub day_location: String,
    pub tint: [Rgb; 5],
    pub springs: SpringState,
    pub current_image: Option<Arc<RenderImage>>,
    pub labels: CardLabels,

    scene: Option<SceneEngine>,
    painter: Option<Painter>,
    resampler: Resampler,
    rgba_u32: Vec<u32>,
    bgra_cap: usize,
    pending_drop: Vec<Arc<RenderImage>>,
    drawn_sign: Option<DrawnSign>,
    label_key: Option<LabelKey>,
    lightning: LightningState,
    start_instant: Instant,
    last_frame_instant: Instant,
    reduced_motion: bool,
    bench_enabled: bool,
}

impl SceneHost {
    pub fn new(dpr: f32, reduced_motion: bool) -> Self {
        let now = Instant::now();
        Self {
            layout: None,
            stage_size: (0.0, 0.0),
            dpr,
            day_id: 0,
            day_key: String::new(),
            day: None,
            day_before: false,
            day_after: false,
            day_location: String::new(),
            tint: [
                [10, 21, 38],
                [23, 55, 90],
                [91, 143, 168],
                [247, 230, 180],
                [10, 21, 38],
            ],
            springs: SpringState::default(),
            current_image: None,
            labels: CardLabels::default(),
            scene: None,
            painter: None,
            resampler: Resampler::new(),
            rgba_u32: Vec::new(),
            bgra_cap: 0,
            pending_drop: Vec::new(),
            drawn_sign: None,
            label_key: None,
            lightning: LightningState::default(),
            start_instant: now,
            last_frame_instant: now,
            reduced_motion,
            bench_enabled: std::env::var_os("HALCYON_BENCH").is_some(),
        }
    }

    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn invalidate(&mut self) {
        self.drawn_sign = None;
        self.label_key = None;
    }

    pub fn set_day(&mut self, day: Day, day_key: String) {
        self.day_id = self.day_id.wrapping_add(1);
        self.day = Some(day);
        self.day_key = day_key;
        self.invalidate();
    }

    pub fn clear_day(&mut self) {
        self.day = None;
        self.day_key.clear();
        self.label_key = None;
        self.day_location.clear();
        self.labels = CardLabels::default();
        self.drawn_sign = None;
        // Drop the stale frame so the empty state ("Add a place") renders
        // instead of the removed city's last scene. The GPU image itself
        // is reclaimed via pending_drop on the next step_and_render pass.
        if let Some(img) = self.current_image.take() {
            self.pending_drop.push(img);
        }
    }

    pub fn update_viewport(&mut self, stage_w: f32, stage_h: f32, dpr: f32) {
        if (stage_w - self.stage_size.0).abs() > 0.5
            || (stage_h - self.stage_size.1).abs() > 0.5
            || (dpr - self.dpr).abs() > 1e-4
        {
            self.stage_size = (stage_w, stage_h);
            self.dpr = dpr;
            self.layout = measure(stage_w as f64, stage_h as f64, dpr as f64);
            self.drawn_sign = None;
        }
    }

    pub fn sync_spring_target(&mut self, target_h: f64, fresh: bool) {
        let bars = self.day.as_ref().map(|d| d.bars).unwrap_or(24);
        if fresh {
            let clamped = target_h.clamp(0.0, bars.saturating_sub(1) as f64);
            self.springs.h = clamped;
            self.springs.target = clamped;
            self.springs.told = clamped as isize;
            self.springs.mode = SpringMode::Rest;
        } else if self.springs.mode != SpringMode::Drag && self.springs.target.round() != target_h {
            self.springs.travel(
                target_h,
                SpringMode::Glide,
                self.day_before,
                self.day_after,
                bars,
            );
        }
    }

    /// Recomputes card strings only when `(day_id, hour_rounded, clock, location)` changes.
    pub fn ensure_labels(&mut self, clock: u8) {
        let Some(day) = self.day.as_ref() else {
            return;
        };
        let h = self.springs.h.clamp(0.0, 23.999);
        let hour_rounded = js_round(h) as i64;
        let key = LabelKey {
            day_id: self.day_id,
            hour_rounded,
            clock,
            location: self.day_location.clone(),
        };
        if self.label_key.as_ref() == Some(&key) {
            return;
        }
        let hours_txt = hour_label(h, clock);
        let like_txt = condition_label(day, h, clock);
        let deg = js_round(day.temp(h.clamp(0.0, day.bars.saturating_sub(1) as f64))) as i64;
        self.labels = CardLabels {
            line_txt: format!("{} · {}", self.day_location, hours_txt),
            like_txt,
            temp_txt: format!("{deg}°"),
        };
        self.label_key = Some(key);
    }

    pub fn step_and_render(&mut self, window: &mut Window) -> Option<StepResult> {
        // Reclaim previously dropped images (recycling the backing BGRA allocation when possible).
        for old in self.pending_drop.drain(..) {
            let _ = window.drop_image(old);
        }

        let layout = self.layout?;
        let day = self.day.as_ref()?;

        let now = Instant::now();
        let dt_s = (now - self.last_frame_instant).as_secs_f64();
        self.last_frame_instant = now;
        let now_ms_rel = (now - self.start_instant).as_secs_f64() * 1000.0;

        let moving = self.springs.tick(
            dt_s,
            self.day_before,
            self.day_after,
            day.bars,
            self.reduced_motion,
        );
        let turn_event = self.springs.turn(self.day_before, self.day_after, day.bars);

        let h = self.springs.h.clamp(0.0, 23.999);
        let levels = day.levels(h);
        let light = self.lightning.update(
            now_ms_rel,
            self.reduced_motion,
            levels.bolt,
            levels.rain,
            self.springs.v,
        );
        let (t, rain_t) = stepped_clocks(now_ms_rel / 1000.0, levels.rain, self.reduced_motion);
        let sign = DrawnSign {
            day_id: self.day_id,
            h_bits: h.to_bits(),
            t_bits: t.to_bits(),
            rain_t_bits: rain_t.to_bits(),
            flash_bits: light.flash.to_bits(),
            bolt: light.bolt,
            invert: light.invert,
            cells: layout.cells,
            up: layout.up,
            rows: layout.rows,
        };

        if self.drawn_sign != Some(sign) {
            let t0 = self.bench_enabled.then(Instant::now);
            let p = palette_at(day, h);
            let scene = self
                .scene
                .get_or_insert_with(|| SceneEngine::new(layout.cells, layout.up));
            scene.widen(layout.cells, layout.up);
            scene.render(
                self.day_id,
                day,
                &p,
                FrameState {
                    h,
                    t,
                    rain_t,
                    flash: light.flash,
                    bolt: light.bolt,
                },
            );
            let t1 = self.bench_enabled.then(Instant::now);
            let painter = self
                .painter
                .get_or_insert_with(|| Painter::new(layout.cells, layout.up, layout.rows));
            painter.resize(layout.cells, layout.up, layout.rows);
            painter.paint_rgba(day, &p, h, &scene.idx, light.invert, &mut self.rgba_u32);
            self.tint = tint_for(&p, light.invert);
            let t2 = self.bench_enabled.then(Instant::now);

            // Allocate exact final capacity once and move straight into `ImageBuffer` (zero clone!).
            let mut bgra = Vec::with_capacity(self.bgra_cap);
            let (dst_w, dst_h) = self.resampler.resample_bgra(
                &self.rgba_u32,
                layout.cells,
                layout.rows,
                layout.scale,
                &mut bgra,
            );
            self.bgra_cap = bgra.len();
            let t3 = self.bench_enabled.then(Instant::now);
            let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
                ImageBuffer::from_raw(dst_w as u32, dst_h as u32, bgra)?;
            let new_img = Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(buf), 1)));
            if let Some(old) = self.current_image.replace(new_img) {
                self.pending_drop.push(old);
            }
            if let (Some(t0), Some(t1), Some(t2), Some(t3)) = (t0, t1, t2, t3) {
                let t4 = Instant::now();
                eprintln!(
                    "frame {}x{} -> {}x{} h={:.4} mode={:?} moving={} rain={:.2} since={:.0} scene={:.2}ms paint={:.2}ms resample={:.2}ms img={:.2}ms",
                    layout.cells,
                    layout.rows,
                    dst_w,
                    dst_h,
                    h,
                    self.springs.mode,
                    moving,
                    levels.rain,
                    light.since_ms,
                    (t1 - t0).as_secs_f64() * 1000.0,
                    (t2 - t1).as_secs_f64() * 1000.0,
                    (t3 - t2).as_secs_f64() * 1000.0,
                    (t4 - t3).as_secs_f64() * 1000.0,
                );
            }
            self.drawn_sign = Some(sign);
        }

        Some(StepResult {
            needs_raf: moving || light.since_ms < 1100.0,
            rain_level: levels.rain,
            turn_event,
        })
    }
}
