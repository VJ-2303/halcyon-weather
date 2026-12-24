use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use atmos_core::conditions::condition;
use atmos_core::forecast::{day_at, hour_at, Forecast, Place};
use atmos_core::location::current_location;
use atmos_core::scheduler::{fetch_forecast, now_ms, search_places, Scheduler, FRESH_MS};
use atmos_core::settings::{
    home_key, kept_for, place_for, places_of, shown_key, ForecastEntry, HereLocation, SavedState,
    HERE, PLACES_MAX,
};
use atmos_core::storage::{load_forecasts, load_state, save_forecasts, save_state};
use atmos_core::units::{
    system_locale, temperature, to_temperature, units_of, units_to_value, weekday,
    ClockFormat, TempUnit, Units,
};
use atmos_print::{
    condition_label, fit_days, from_weather_code, hour_label, measure, palette_at,
    pixel_icon_size, resample_print_bgra, stepped_clocks, tint_for, Day, DayOptions, FrameState,
    HourSpec, Layout, LightningState, Painter, Rgb, SceneEngine,
    SpringMode, SpringState, REACH,
};
use gpui_kit::{
    bounds, canvas, div, prelude::*, px, size, svg, AnyElement, Bounds, Context,
    Corners, FocusHandle, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, RenderImage, ScrollDelta, ScrollEvent, SharedString, Window,
};
use image::{Frame, ImageBuffer, Rgba};
use smallvec::SmallVec;

use crate::icons::{color_icon_element, ink_icon_element};
use crate::theme::{resolve_font_family, rgb, rgba, CLOSE_HOVER, INK, NEGATIVE, SURFACE, TITLEBAR_HEIGHT_PX};

const HOUR_MS: f64 = 3_600_000.0;
const IDLE_MS: u64 = 60_000;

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

struct HaloStyle {
    font_px: f32,
    weight: FontWeight,
    fg: Rgb,
    sky: Rgb,
    radius_em: f32,
    passes: usize,
    nowrap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pick {
    hour: usize,
    day: usize,
}

struct PopoverState {
    x: f32,
    y: f32,
    query: String,
    results: Vec<Place>,
    search_at: Option<Instant>,
    search_gen: u64,
    selected: usize,
    note: Option<String>,
}

struct MenuState {
    x: f32,
    y: f32,
}

pub struct WeatherApp {
    pub native_decorations: bool,
    font_family: Option<String>,
    focus_handle: FocusHandle,
    locale: String,
    state: SavedState,
    forecasts: BTreeMap<String, ForecastEntry>,
    here: Option<HereLocation>,
    scheduler: Scheduler,
    pick: Option<Pick>,
    reduced_motion: bool,

    // Scene state
    day_id: u64,
    day_key: String,
    day: Option<Day>,
    day_before: bool,
    day_after: bool,
    day_snowed: f64,
    day_location: String,
    layout: Option<Layout>,
    stage_size: (f32, f32),
    dpr: f32,
    scene: Option<SceneEngine>,
    painter: Option<Painter>,
    rgba_u32: Vec<u32>,
    bgra_bytes: Vec<u8>,
    current_image: Option<Arc<RenderImage>>,
    pending_drop: Vec<Arc<RenderImage>>,
    tint: [Rgb; 5],
    drawn_sign: Option<DrawnSign>,

    // Motion & clocks
    springs: SpringState,
    lightning: LightningState,
    start_instant: Instant,
    last_frame_instant: Instant,
    last_input: Instant,
    last_click_instant: Option<Instant>,
    timer_armed: bool,
    in_flight: Vec<String>,

    // Pointer scrubbing
    dragging: bool,
    drag_from: f64,
    drag_at_x: f32,
    wheel_rolled: f32,

    // Overlays
    popover: Option<PopoverState>,
    menu: Option<MenuState>,
}

impl WeatherApp {
    pub fn new(native_decorations: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = load_state();
        let forecasts = load_forecasts();
        let here = current_location();
        let locale = system_locale();
        let all_fonts = cx.text_system().all_font_names();
        let font_family = resolve_font_family(&all_fonts);
        let reduced_motion = std::env::var("ATMOS_REDUCED_MOTION")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let now = Instant::now();

        let mut app = Self {
            native_decorations,
            font_family,
            focus_handle,
            locale,
            state,
            forecasts,
            here,
            scheduler: Scheduler::new(),
            pick: None,
            reduced_motion,
            day_id: 0,
            day_key: String::new(),
            day: None,
            day_before: false,
            day_after: false,
            day_snowed: 0.0,
            day_location: String::new(),
            layout: None,
            stage_size: (0.0, 0.0),
            dpr: window.scale_factor(),
            scene: None,
            painter: None,
            rgba_u32: Vec::new(),
            bgra_bytes: Vec::new(),
            current_image: None,
            pending_drop: Vec::new(),
            tint: [[10, 21, 38], [23, 55, 90], [91, 143, 168], [247, 230, 180], [10, 21, 38]],
            drawn_sign: None,
            springs: SpringState::default(),
            lightning: LightningState::default(),
            start_instant: now,
            last_frame_instant: now,
            last_input: now,
            last_click_instant: None,
            timer_armed: false,
            in_flight: Vec::new(),
            dragging: false,
            drag_from: 0.0,
            drag_at_x: 0.0,
            wheel_rolled: 0.0,
            popover: None,
            menu: None,
        };

        app.sync_day_from_state();

        // Initial refresh for shown place + all active places (mirrors boot.js).
        app.tick_refresh(cx, false);
        app.spawn_periodic_tick(cx);

        app
    }

    fn units(&self) -> Units {
        units_of(self.state.units.as_ref(), &self.locale)
    }

    fn place_key(&self) -> Option<String> {
        shown_key(&self.state, self.here.as_ref())
    }

    fn current_forecast(&self) -> Option<&Forecast> {
        let key = self.place_key()?;
        kept_for(&self.forecasts, Some(&key))?.forecast.as_ref()
    }

    fn current_error(&self) -> Option<&str> {
        let key = self.place_key()?;
        kept_for(&self.forecasts, Some(&key))?.error.as_deref()
    }

    fn day_start_idx(forecast: &Forecast, day_idx: usize) -> usize {
        forecast
            .daily
            .time
            .get(day_idx)
            .and_then(|&t| hour_at(&forecast.hourly, t))
            .unwrap_or(0)
    }

    fn spawn_periodic_tick(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(60)).await;
                let ok = this.update(cx, |app, cx| {
                    // Check idle reset to now (panel.js:144–150)
                    if app.pick.is_some()
                        && app.popover.is_none()
                        && app.last_input.elapsed().as_millis() as u64 >= IDLE_MS
                    {
                        app.pick = None;
                    }
                    app.sync_day_from_state();
                    app.tick_refresh(cx, false);
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn tick_refresh(&mut self, cx: &mut Context<Self>, force: bool) {
        if self.scheduler.prune(&self.state, self.here.as_ref(), &mut self.forecasts) {
            let _ = save_forecasts(&self.forecasts);
        }
        let mut keys = Vec::new();
        if self.here.is_some() {
            keys.push(HERE.to_string());
        }
        for p in places_of(&self.state) {
            keys.push(p.id);
        }
        let now = now_ms();
        for key in keys {
            if self.in_flight.contains(&key) {
                continue;
            }
            if !self
                .scheduler
                .should_fetch(&key, &self.state, self.here.as_ref(), &self.forecasts, now, force)
            {
                continue;
            }
            let Some(place) = place_for(&key, &self.state, self.here.as_ref()) else {
                continue;
            };
            self.in_flight.push(place.key.clone());
            let pk = place.key.clone();
            let lat = place.lat;
            let lon = place.lon;
            let label = place.name.clone();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move { fetch_forecast(lat, lon) })
                    .await;
                let _ = this.update(cx, |app, cx| {
                    app.in_flight.retain(|k| k != &pk);
                    let kept = app.forecasts.get(&pk).cloned();
                    let entry = match res {
                        Ok(fc) => app
                            .scheduler
                            .record_success(&pk, lat, lon, label, fc, now_ms()),
                        Err(err) => app.scheduler.record_failure(
                            &pk,
                            lat,
                            lon,
                            label,
                            kept.as_ref(),
                            err,
                            now_ms(),
                        ),
                    };
                    app.forecasts.insert(pk, entry);
                    let _ = save_forecasts(&app.forecasts);
                    app.sync_day_from_state();
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn refresh_key(&mut self, key: &str, force: bool, cx: &mut Context<Self>) {
        if self.in_flight.contains(&key.to_string()) {
            return;
        }
        let Some(place) = place_for(key, &self.state, self.here.as_ref()) else {
            return;
        };
        let now = now_ms();
        if !force {
            if let Some(k) = self.forecasts.get(&place.key) {
                if (k.lat - place.lat).abs() < 1e-3
                    && (k.lon - place.lon).abs() < 1e-3
                    && (now - k.at) < FRESH_MS
                {
                    return;
                }
            }
        }
        self.in_flight.push(place.key.clone());
        let pk = place.key.clone();
        let lat = place.lat;
        let lon = place.lon;
        let label = place.name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { fetch_forecast(lat, lon) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.in_flight.retain(|k| k != &pk);
                let kept = app.forecasts.get(&pk).cloned();
                let entry = match res {
                    Ok(fc) => app
                        .scheduler
                        .record_success(&pk, lat, lon, label, fc, now_ms()),
                    Err(err) => app.scheduler.record_failure(
                        &pk,
                        lat,
                        lon,
                        label,
                        kept.as_ref(),
                        err,
                        now_ms(),
                    ),
                };
                app.forecasts.insert(pk, entry);
                let _ = save_forecasts(&app.forecasts);
                app.sync_day_from_state();
                cx.notify();
            });
        })
        .detach();
    }

    fn sync_day_from_state(&mut self) {
        let units = self.units();
        let Some(key) = self.place_key() else {
            self.day = None;
            self.day_key.clear();
            return;
        };
        let Some(place) = place_for(&key, &self.state, self.here.as_ref()) else {
            self.day = None;
            self.day_key.clear();
            return;
        };
        let Some(forecast) = kept_for(&self.forecasts, Some(&key)).and_then(|k| k.forecast.as_ref())
        else {
            self.day = None;
            self.day_key.clear();
            return;
        };

        let now = now_ms();
        let live_hour = hour_at(&forecast.hourly, now).unwrap_or(0);
        if let Some(p) = self.pick {
            if p.hour >= forecast.hourly.time.len() {
                self.pick = None;
            }
        }
        let today = day_at(&forecast.daily, now).unwrap_or(0);
        let live = self.pick.is_none();
        let index = if live { live_hour } else { self.pick.unwrap().hour };
        let day_idx = if live { today } else { self.pick.unwrap().day };

        let from = Self::day_start_idx(forecast, day_idx);
        let daily_t = forecast.daily.time.get(day_idx).copied().unwrap_or(0.0);
        let sunrise = forecast
            .daily
            .sunrise
            .get(day_idx)
            .copied()
            .flatten()
            .map(|t| (t - daily_t) / HOUR_MS);
        let sunset = forecast
            .daily
            .sunset
            .get(day_idx)
            .copied()
            .flatten()
            .map(|t| (t - daily_t) / HOUR_MS);

        let before = day_idx > today;
        let after = forecast
            .daily
            .max
            .get(day_idx + 1)
            .copied()
            .flatten()
            .is_some()
            && Self::day_start_idx(forecast, day_idx + 1) > from;
        let prev_snow_count = forecast.hourly.code[from.saturating_sub(24)..from]
            .iter()
            .filter(|c| c.map(|v| from_weather_code(v as i32).0 == "snow").unwrap_or(false))
            .count();
        let snowed = if prev_snow_count > 1 { 1.0 } else { 0.0 };

        let unit_tag = match units.temperature {
            TempUnit::F => "F",
            TempUnit::C => "C",
        };
        let key_sig = format!(
            "{}|{}|{}|{}|{:?}|{:?}|{}|{}|{}",
            key,
            forecast.current.time,
            day_idx,
            from,
            sunrise,
            sunset,
            unit_tag,
            snowed,
            forecast.current.temperature
        );
        let fresh = self.day.is_none();
        if key_sig != self.day_key {
            let mut hours = Vec::with_capacity(25);
            for k in 0..25 {
                let i = from + k;
                if i >= forecast.hourly.time.len() {
                    break;
                }
                let (raw_t, raw_code) = if i == live_hour {
                    (Some(forecast.current.temperature), forecast.current.code)
                } else {
                    (
                        forecast.hourly.temperature.get(i).copied().flatten(),
                        forecast.hourly.code.get(i).copied().flatten(),
                    )
                };
                let conv_t = raw_t.map(|c| to_temperature(c, units));
                hours.push(HourSpec::from_code(conv_t, raw_code.map(|c| c as i32)));
            }
            let day = Day::new(
                &hours,
                DayOptions {
                    sunrise,
                    sunset,
                    from: (day_idx * 24) as f64,
                    snowed,
                },
            );
            self.day_id = self.day_id.wrapping_add(1);
            self.day = Some(day);
            self.day_key = key_sig;
            self.drawn_sign = None;
        }
        self.day_before = before;
        self.day_after = after;
        self.day_snowed = snowed;
        self.day_location = place.name;

        let target_h = index.saturating_sub(from) as f64;
        let bars = self.day.as_ref().map(|d| d.bars).unwrap_or(24);
        if fresh {
            let clamped = target_h.clamp(0.0, bars.saturating_sub(1) as f64);
            self.springs.h = clamped;
            self.springs.target = clamped;
            self.springs.told = clamped as isize;
            self.springs.mode = SpringMode::Rest;
        } else if self.springs.mode != SpringMode::Drag && self.springs.target.round() != target_h {
            self.springs
                .travel(target_h, SpringMode::Glide, self.day_before, self.day_after, bars);
        }
    }

    fn on_hour_pick(&mut self, hour: usize, day_delta: isize) {
        let Some(forecast) = self.current_forecast() else {
            return;
        };
        let now = now_ms();
        let today = day_at(&forecast.daily, now).unwrap_or(0);
        let cur_day = self.pick.map(|p| p.day).unwrap_or(today);
        let next_day = (cur_day as isize + day_delta).max(0) as usize;
        let index = Self::day_start_idx(forecast, next_day) + hour;
        let live_hour = hour_at(&forecast.hourly, now).unwrap_or(0);
        self.pick = if index == live_hour {
            None
        } else {
            Some(Pick {
                hour: index,
                day: next_day,
            })
        };
        self.sync_day_from_state();
    }

    fn reset_to_now(&mut self, cx: &mut Context<Self>) {
        if self.pick.is_none() || self.popover.is_some() {
            return;
        }
        self.pick = None;
        self.sync_day_from_state();
        cx.notify();
    }

    fn save_and_sync(&mut self, cx: &mut Context<Self>) {
        let _ = save_state(&self.state);
        self.sync_day_from_state();
        cx.notify();
    }

    fn open_places(&mut self, x: f32, y: f32) {
        if self.popover.is_some() {
            self.popover = None;
            return;
        }
        self.menu = None;
        self.popover = Some(PopoverState {
            x,
            y,
            query: String::new(),
            results: Vec::new(),
            search_at: None,
            search_gen: 0,
            selected: 0,
            note: None,
        });
    }

    fn schedule_search(&mut self, cx: &mut Context<Self>) {
        let Some(pop) = self.popover.as_mut() else {
            return;
        };
        pop.search_gen = pop.search_gen.wrapping_add(1);
        let my_gen = pop.search_gen;
        let words = pop.query.trim().to_string();
        pop.results.clear();
        pop.note = None;
        pop.selected = 0;
        if words.chars().count() < 2 {
            pop.search_at = None;
            return;
        }
        pop.search_at = Some(Instant::now());
        let lang: String = self.locale.chars().take(2).collect();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(260)).await;
            let still_current = this
                .update(cx, |app, _| {
                    app.popover
                        .as_ref()
                        .map(|p| p.search_gen == my_gen && p.query.trim() == words)
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            if !still_current {
                return;
            }
            let res = cx
                .background_executor()
                .spawn(async move { search_places(&words, &lang) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Some(pop) = app.popover.as_mut() {
                    if pop.search_gen == my_gen {
                        pop.results = res.unwrap_or_default();
                        pop.search_at = None;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn choose_saved_place(&mut self, key: String, cx: &mut Context<Self>) {
        self.popover = None;
        self.menu = None;
        self.pick = None;
        self.state.shown = Some(key.clone());
        self.save_and_sync(cx);
        self.refresh_key(&key, false, cx);
    }

    fn choose_search_result(&mut self, place: Place, cx: &mut Context<Self>) {
        let mut places = places_of(&self.state);
        if !places.iter().any(|p| p.id == place.id) {
            if places.len() >= PLACES_MAX {
                if let Some(pop) = self.popover.as_mut() {
                    pop.note = Some(format!("That’s {PLACES_MAX} places: remove one first."));
                }
                cx.notify();
                return;
            }
            places.push(place.clone());
        }
        self.state.places = places;
        self.state.shown = Some(place.id.clone());
        self.popover = None;
        self.pick = None;
        self.save_and_sync(cx);
        self.refresh_key(&place.id, false, cx);
    }

    fn remove_place(&mut self, id: &str, cx: &mut Context<Self>) {
        let places: Vec<Place> = places_of(&self.state)
            .into_iter()
            .filter(|p| p.id != id)
            .collect();
        self.state.places = places;
        if self.state.shown.as_deref() == Some(id) {
            self.state.shown = home_key(&self.state, self.here.as_ref());
        }
        let _ = self
            .scheduler
            .prune(&self.state, self.here.as_ref(), &mut self.forecasts);
        let _ = save_forecasts(&self.forecasts);
        self.save_and_sync(cx);
    }

    fn schedule_rest_timer(&mut self, rain: f64, cx: &mut Context<Self>) {
        if self.timer_armed || self.reduced_motion {
            return;
        }
        self.timer_armed = true;
        let delay_ms = if rain > 0.02 { 34 } else { 75 };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(delay_ms))
                .await;
            let _ = this.update(cx, |app, cx| {
                app.timer_armed = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn step_and_render_scene(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Drop previously replaced images now that the previous frame has finished.
        for old in self.pending_drop.drain(..) {
            let _ = window.drop_image(old);
        }

        let Some(layout) = self.layout else {
            return;
        };
        let Some(day) = self.day.as_ref() else {
            return;
        };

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
        if let Some((new_h, delta)) = self.springs.turn(self.day_before, self.day_after, day.bars) {
            self.drag_from -= delta as f64 * 24.0;
            self.on_hour_pick(new_h, delta);
        }

        let Some(day) = self.day.as_ref() else {
            return;
        };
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
            let t0 = Instant::now();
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
            let t1 = Instant::now();
            let painter = self
                .painter
                .get_or_insert_with(|| Painter::new(layout.cells, layout.up, layout.rows));
            painter.resize(layout.cells, layout.up, layout.rows);
            painter.paint_rgba(day, &p, h, &scene.idx, light.invert, &mut self.rgba_u32);
            self.tint = tint_for(&p, light.invert);
            let t2 = Instant::now();

            let (dst_w, dst_h) = resample_print_bgra(
                &self.rgba_u32,
                layout.cells,
                layout.rows,
                layout.scale,
                &mut self.bgra_bytes,
            );
            let t3 = Instant::now();
            let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
                ImageBuffer::from_raw(dst_w as u32, dst_h as u32, self.bgra_bytes.clone())
                    .expect("valid bgra buffer");
            let frame = Frame::new(buf);
            let new_img = Arc::new(RenderImage::new(SmallVec::from_elem(frame, 1)));
            if let Some(old) = self.current_image.replace(new_img) {
                self.pending_drop.push(old);
            }
            let t4 = Instant::now();
            if std::env::var_os("ATMOS_BENCH").is_some() {
                eprintln!(
                    "frame {}x{} -> {}x{}: scene={:.2}ms paint={:.2}ms resample={:.2}ms img={:.2}ms",
                    layout.cells,
                    layout.rows,
                    dst_w,
                    dst_h,
                    (t1 - t0).as_secs_f64() * 1000.0,
                    (t2 - t1).as_secs_f64() * 1000.0,
                    (t3 - t2).as_secs_f64() * 1000.0,
                    (t4 - t3).as_secs_f64() * 1000.0,
                );
            }
            self.drawn_sign = Some(sign);
        }

        if moving || light.since_ms < 1100.0 {
            window.request_animation_frame();
        } else {
            self.schedule_rest_timer(levels.rain, cx);
        }
    }

    fn render_halo_text(&self, text: String, style: HaloStyle) -> AnyElement {
        let HaloStyle {
            font_px,
            weight,
            fg,
            sky,
            radius_em: halo_radius_em,
            passes: halo_passes,
            nowrap,
        } = style;
        let r = (font_px * halo_radius_em).max(1.0);
        let halo_alpha = if halo_passes >= 3 { 0.24 } else { 0.30 };
        let halo_col = rgba(sky, halo_alpha);
        let mut container = div().relative();
        if nowrap {
            container = container.whitespace_nowrap();
        }
        // Soft multi-ring halo approximating CSS stacked `0 0 .18em` / `0 0 .06em` text-shadow.
        let rings: &[(f32, f32)] = if halo_passes >= 3 {
            &[
                (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0),
                (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7),
                (0.5, 0.0), (-0.5, 0.0), (0.0, 0.5), (0.0, -0.5),
            ]
        } else {
            &[
                (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0),
                (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7),
            ]
        };
        for &(ox, oy) in rings {
            let mut layer = div()
                .absolute()
                .left(px(ox * r))
                .top(px(oy * r))
                .text_size(px(font_px))
                .font_weight(weight)
                .text_color(halo_col)
                .child(text.clone());
            if nowrap {
                layer = layer.whitespace_nowrap();
            }
            container = container.child(layer);
        }
        let mut top = div()
            .relative()
            .text_size(px(font_px))
            .font_weight(weight)
            .text_color(rgb(fg))
            .child(text);
        if nowrap {
            top = top.whitespace_nowrap();
        }
        container.child(top).into_any_element()
    }

    fn render_titlebar(&self, window: &Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let is_max = window.is_maximized();
        div()
            .h(px(TITLEBAR_HEIGHT_PX))
            .w_full()
            .flex()
            .items_center()
            .pl(px(12.0))
            .gap(px(9.0))
            .bg(rgba(SURFACE, 0.88))
            .border_b_1()
            .border_color(rgba(INK, 0.07))
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.start_window_move();
            })
            .child(
                svg()
                    .path("icon.svg")
                    .w(px(16.0))
                    .h(px(16.0))
                    .text_color(rgba(INK, 0.8)),
            )
            .child(
                div()
                    .text_size(px(12.16))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(INK, 0.8))
                    .child("Weather"),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .h_full()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .id("win-min")
                            .w(px(46.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgba(INK, 0.75))
                            .hover(|s| s.bg(rgba(INK, 0.1)).text_color(rgb(INK)))
                            .on_mouse_down(MouseButton::Left, |_, window, _| window.minimize_window())
                            .child(div().w(px(10.0)).h(px(1.0)).bg(rgba(INK, 0.8))),
                    )
                    .child(
                        div()
                            .id("win-max")
                            .w(px(46.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgba(INK, 0.75))
                            .hover(|s| s.bg(rgba(INK, 0.1)).text_color(rgb(INK)))
                            .on_mouse_down(MouseButton::Left, |_, window, _| window.zoom_window())
                            .child(
                                div()
                                    .w(px(if is_max { 8.0 } else { 9.0 }))
                                    .h(px(if is_max { 8.0 } else { 9.0 }))
                                    .border_1()
                                    .border_color(rgba(INK, 0.8)),
                            ),
                    )
                    .child(
                        div()
                            .id("win-close")
                            .w(px(46.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgba(INK, 0.75))
                            .hover(|s| s.bg(rgb(CLOSE_HOVER)).text_color(rgb(INK)))
                            .on_mouse_down(MouseButton::Left, |_, window, _| window.remove_window())
                            .child(
                                svg()
                                    .path("icons/close.svg")
                                    .w(px(10.0))
                                    .h(px(10.0))
                                    .text_color(rgba(INK, 0.85)),
                            ),
                    ),
            )
    }

    fn render_days(&self, layout: Layout, cx: &mut Context<Self>) -> AnyElement {
        let Some(forecast) = self.current_forecast() else {
            return div().into_any_element();
        };
        let now = now_ms();
        let Some(today) = day_at(&forecast.daily, now) else {
            return div().into_any_element();
        };
        let chosen = self.pick.map(|p| p.day).unwrap_or(today);
        let units = self.units();
        let cell = layout.cell as f32;
        let pad_x = cell * 6.0;
        let days_h = layout.days_height_px as f32;
        let font_sz = (cell * 4.9).clamp(11.0, 17.0);
        let show_low = days_h > 104.0;
        let show_icon = days_h > 78.0;
        let icon_px = pixel_icon_size(self.dpr as f64) as f32;
        let days_w = (self.stage_size.0 - pad_x * 2.0).max(0.0);
        let fit = fit_days(days_w as f64, layout.cell);

        let ink1 = self.tint[1];
        let ink2 = self.tint[2];
        let ink3 = self.tint[3];

        let mut row = div()
            .absolute()
            .top(px(layout.card_foot_px as f32))
            .left(px(pad_x))
            .right(px(pad_x))
            .h(px(days_h))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(font_sz));

        let mut shown_count = 0usize;
        for (d, &time) in forecast.daily.time.iter().enumerate() {
            if d < today || forecast.daily.max.get(d).copied().flatten().is_none() {
                continue;
            }
            if shown_count >= fit {
                break;
            }
            shown_count += 1;
            let code = forecast.daily.code.get(d).copied().flatten().unwrap_or(0.0) as i32;
            let cond = condition(code, true);
            let is_on = d == chosen;
            let wname = weekday(time, forecast.timezone.as_deref());
            let hi = temperature(forecast.daily.max.get(d).copied().flatten(), units, false);
            let lo = temperature(forecast.daily.min.get(d).copied().flatten(), units, false);

            let mut btn = div()
                .id(SharedString::from(format!("day-{d}")))
                .w(px(cell * 19.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(3.0))
                .py(px(4.0))
                .cursor_pointer()
                .opacity(if is_on { 1.0 } else { 0.62 })
                .hover(|s| s.opacity(if is_on { 1.0 } else { 0.85 }))
                .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    app.last_input = Instant::now();
                    let Some(fc) = app.current_forecast() else {
                        return;
                    };
                    let today = day_at(&fc.daily, now_ms()).unwrap_or(0);
                    if app.pick.map(|p| p.day) == Some(d) || d == today {
                        app.pick = None;
                    } else if let Some(&dt) = fc.daily.time.get(d) {
                        app.pick = hour_at(&fc.hourly, dt + 14.0 * HOUR_MS).map(|h| Pick { hour: h, day: d });
                    }
                    app.sync_day_from_state();
                    cx.notify();
                }))
                .child(
                    div()
                        .font_weight(if is_on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(rgb(if is_on { ink3 } else { ink2 }))
                        .child(wname),
                );
            if show_icon {
                btn = btn.child(ink_icon_element(
                    cond.icon,
                    icon_px,
                    ink1,
                    ink2,
                    ink3,
                    if is_on { 1.0 } else { 0.62 },
                ));
            }
            btn = btn.child(div().text_color(rgb(ink3)).child(hi));
            if show_low {
                btn = btn.child(div().text_color(rgb(ink2)).child(lo));
            }
            row = row.child(btn);
        }

        row.into_any_element()
    }

    fn render_popover(&self, win_w: f32, win_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(pop) = self.popover.as_ref() else {
            return div().into_any_element();
        };
        let pop_w = (320.0f32).min(win_w - 20.0).max(160.0);
        let left = pop.x.min(win_w - pop_w - 10.0).max(10.0);
        let top = pop.y.min(win_h - 300.0 - 10.0).max(10.0);
        let max_h = (440.0f32).min(win_h - top - 10.0).max(120.0);
        let words = pop.query.trim();
        let units = self.units();
        let active_key = self.place_key();

        let mut list = div()
            .id("place-list")
            .flex()
            .flex_col()
            .px(px(6.0))
            .pb(px(6.0))
            .overflow_y_scroll();
        if let Some(note) = &pop.note {
            list = list.child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .text_size(px(11.5))
                    .text_color(rgba(INK, 0.5))
                    .child(note.clone()),
            );
        } else if words.is_empty() {
            let mut items: Vec<(String, String, String, bool)> = Vec::new();
            if let Some(h) = &self.here {
                items.push((
                    HERE.to_string(),
                    h.label.clone().unwrap_or_else(|| "Your location".into()),
                    "Your location".into(),
                    false,
                ));
            }
            for p in places_of(&self.state) {
                items.push((p.id, p.name, p.sub, true));
            }
            for (idx, (key, name, sub, removable)) in items.into_iter().enumerate() {
                let is_on = active_key.as_deref() == Some(key.as_str()) || idx == pop.selected;
                let now_c = kept_for(&self.forecasts, Some(&key))
                    .and_then(|k| k.forecast.as_ref())
                    .map(|f| &f.current);
                let mut row = div()
                    .id(SharedString::from(format!("prow-{key}")))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(8.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .bg(if is_on { rgba(INK, 0.09) } else { rgba(INK, 0.0) })
                    .hover(|s| s.bg(rgba(INK, 0.09)))
                    .on_mouse_down(MouseButton::Left, cx.listener({
                        let key = key.clone();
                        move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.choose_saved_place(key.clone(), cx);
                        }
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(13.0)).text_color(rgb(INK)).truncate().child(name))
                            .child(div().text_size(px(11.0)).text_color(rgba(INK, 0.5)).truncate().child(sub)),
                    );
                if let Some(cur) = now_c {
                    let cond = condition(cur.code.unwrap_or(0.0) as i32, cur.is_day);
                    row = row
                        .child(color_icon_element(cond.icon, !cur.is_day, 20.0))
                        .child(
                            div()
                                .min_w(px(28.0))
                                .text_size(px(13.0))
                                .text_color(rgba(INK, 0.74))
                                .child(temperature(Some(cur.temperature), units, false)),
                        );
                }
                if removable {
                    let rem_id = key.clone();
                    row = row.child(
                        div()
                            .id(SharedString::from(format!("rem-{key}")))
                            .w(px(22.0))
                            .h(px(22.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .cursor_pointer()
                            .text_color(rgba(INK, 0.5))
                            .hover(|s| s.text_color(rgb(NEGATIVE)))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                                cx.stop_propagation();
                                app.remove_place(&rem_id, cx);
                            }))
                            .child(
                                svg()
                                    .path("icons/close.svg")
                                    .w(px(12.0))
                                    .h(px(12.0))
                                    .text_color(rgba(INK, 0.6)),
                            ),
                    );
                }
                list = list.child(row);
            }
        } else if !pop.results.is_empty() {
            for (idx, place) in pop.results.iter().enumerate() {
                let p_clone = place.clone();
                let is_sel = idx == pop.selected;
                list = list.child(
                    div()
                        .id(SharedString::from(format!("res-{}", place.id)))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(8.0))
                        .py(px(7.0))
                        .rounded(px(8.0))
                        .cursor_pointer()
                        .bg(if is_sel { rgba(INK, 0.09) } else { rgba(INK, 0.0) })
                        .hover(|s| s.bg(rgba(INK, 0.09)))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.choose_search_result(p_clone.clone(), cx);
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(div().text_size(px(13.0)).text_color(rgb(INK)).truncate().child(place.name.clone()))
                                .child(div().text_size(px(11.0)).text_color(rgba(INK, 0.5)).truncate().child(place.sub.clone())),
                        ),
                );
            }
        } else {
            let searching = pop
                .search_at
                .map(|t| t.elapsed().as_millis() < 1500)
                .unwrap_or(false);
            list = list.child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .text_size(px(11.5))
                    .text_color(rgba(INK, 0.5))
                    .child(if searching {
                        "Searching…"
                    } else {
                        "No places by that name."
                    }),
            );
        }

        div()
            .id("places-popover")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(pop_w))
            .max_h(px(max_h))
            .flex()
            .flex_col()
            .rounded(px(12.0))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgba(INK, 0.08))
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .m(px(8.0))
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .bg(rgba(INK, 0.09))
                    .text_size(px(13.0))
                    .text_color(if pop.query.is_empty() {
                        rgba(INK, 0.3)
                    } else {
                        rgb(INK)
                    })
                    .child(if pop.query.is_empty() {
                        "Add a place…".to_string()
                    } else {
                        format!("{}|", pop.query)
                    }),
            )
            .child(list)
            .into_any_element()
    }

    fn render_context_menu(&self, win_w: f32, win_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(menu) = self.menu.as_ref() else {
            return div().into_any_element();
        };
        let menu_w = 256.0f32;
        let left = menu.x.min(win_w - menu_w - 8.0).max(8.0);
        let top = menu.y.min(win_h - 260.0).max(8.0);
        let units = self.units();
        let active_key = self.place_key();
        let error = self.current_error().map(|s| s.to_string());

        let mut places_list: Vec<(String, String)> = Vec::new();
        if let Some(h) = &self.here {
            places_list.push((
                HERE.to_string(),
                h.label.clone().unwrap_or_else(|| "Your location".into()),
            ));
        }
        for p in places_of(&self.state) {
            places_list.push((p.id, p.name));
        }

        let item = |id: &str, icon: &str, label: String, checked: bool| {
            div()
                .id(SharedString::from(id.to_string()))
                .flex()
                .items_center()
                .gap(px(10.0))
                .px(px(12.0))
                .py(px(7.0))
                .rounded(px(6.0))
                .text_size(px(12.48))
                .text_color(rgba(INK, if checked { 1.0 } else { 0.85 }))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(INK, 0.1)).text_color(rgb(INK)))
                .child(
                    svg()
                        .path(icon.to_string())
                        .w(px(16.0))
                        .h(px(16.0))
                        .text_color(rgba(INK, 0.6)),
                )
                .child(div().flex_1().child(label))
                .child(if checked {
                    div().text_size(px(11.0)).text_color(rgba(INK, 0.7)).child("✓")
                } else {
                    div()
                })
        };

        let sep = || div().h(px(1.0)).my(px(4.0)).bg(rgba(INK, 0.08));

        let mut panel = div()
            .id("context-menu")
            .absolute()
            .left(px(left))
            .top(px(top))
            .min_w(px(250.0))
            .max_w(px(260.0))
            .p(px(5.0))
            .rounded(px(10.0))
            .bg(rgba(SURFACE, 0.88))
            .border_1()
            .border_color(rgba(INK, 0.1))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());

        if places_list.len() > 1 {
            for (pid, label) in places_list {
                let checked = active_key.as_deref() == Some(pid.as_str());
                let pid_c = pid.clone();
                panel = panel.child(
                    item(&format!("ctx-p-{pid}"), "icons/menu-place.svg", label, checked)
                        .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.choose_saved_place(pid_c.clone(), cx);
                        })),
                );
            }
        }

        panel = panel
            .child(
                item("ctx-places", "icons/menu-places.svg", "Add or remove places…".into(), false)
                    .on_mouse_down(MouseButton::Left, cx.listener({
                        let mx = menu.x;
                        let my = menu.y;
                        move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.menu = None;
                            app.open_places(mx, my);
                            cx.notify();
                        }
                    })),
            )
            .child(sep())
            .child(
                item(
                    "ctx-temp",
                    "icons/menu-temperature.svg",
                    if units.temperature == TempUnit::C {
                        "Show °F".into()
                    } else {
                        "Show °C".into()
                    },
                    false,
                )
                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                    cx.stop_propagation();
                    let mut u = app.units();
                    u.temperature = if u.temperature == TempUnit::C {
                        TempUnit::F
                    } else {
                        TempUnit::C
                    };
                    app.state.units = Some(units_to_value(u));
                    app.menu = None;
                    app.save_and_sync(cx);
                })),
            )
            .child(
                item(
                    "ctx-clock",
                    "icons/menu-clock.svg",
                    if units.clock == ClockFormat::H24 {
                        "12-hour clock".into()
                    } else {
                        "24-hour clock".into()
                    },
                    false,
                )
                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                    cx.stop_propagation();
                    let mut u = app.units();
                    u.clock = if u.clock == ClockFormat::H24 {
                        ClockFormat::H12
                    } else {
                        ClockFormat::H24
                    };
                    app.state.units = Some(units_to_value(u));
                    app.menu = None;
                    app.save_and_sync(cx);
                })),
            )
            .child(sep());

        if let Some(err) = error {
            panel = panel.child(
                div()
                    .px(px(12.0))
                    .py(px(7.0))
                    .text_size(px(12.48))
                    .text_color(rgba(INK, 0.5))
                    .child(err),
            );
        }

        if let Some(key) = active_key {
            panel = panel.child(
                item("ctx-refresh", "icons/menu-refresh.svg", "Refresh".into(), false)
                    .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                        cx.stop_propagation();
                        app.menu = None;
                        app.refresh_key(&key, true, cx);
                        cx.notify();
                    })),
            );
        }

        panel = panel
            .child(
                item(
                    "ctx-om",
                    "icons/menu-forecast.svg",
                    "Weather by Open-Meteo".into(),
                    false,
                )
                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                    cx.stop_propagation();
                    app.menu = None;
                    cx.open_url("https://open-meteo.com/");
                    cx.notify();
                })),
            )
            .child(
                item(
                    "ctx-art",
                    "icons/menu-art.svg",
                    "Art by Aaditya Chowdhury".into(),
                    false,
                )
                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                    cx.stop_propagation();
                    app.menu = None;
                    cx.open_url("https://chatcn.dev/docs/components/pixel-weather");
                    cx.notify();
                })),
            );

        panel.into_any_element()
    }
}

impl Render for WeatherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let win_w = viewport.width.as_f32();
        let win_h = viewport.height.as_f32();
        let tb_h = if self.native_decorations { 0.0 } else { TITLEBAR_HEIGHT_PX };
        let stage_w = win_w.max(1.0);
        let stage_h = (win_h - tb_h).max(1.0);
        let dpr = window.scale_factor();

        if (stage_w - self.stage_size.0).abs() > 0.5
            || (stage_h - self.stage_size.1).abs() > 0.5
            || (dpr - self.dpr).abs() > 1e-4
        {
            self.stage_size = (stage_w, stage_h);
            self.dpr = dpr;
            self.layout = measure(stage_w as f64, stage_h as f64, dpr as f64);
            self.drawn_sign = None;
        }

        self.step_and_render_scene(window, cx);

        let bg_ink = rgb(self.tint[0]);
        let fg_ink = rgb(self.tint[3]);
        let sky_rgb = self.tint[4];
        let units = self.units();
        let has_forecast = self.day.is_some();

        let mut root = div()
            .id("weather-root")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_ink)
            .text_color(fg_ink)
            .overflow_hidden()
            .on_key_down(cx.listener(|app, ev: &KeyDownEvent, _, cx| {
                app.last_input = Instant::now();
                let key = ev.keystroke.key.as_str();

                // Popover keyboard navigation first (matches panel.js listener order).
                if app.popover.is_some() {
                    if key == "escape" {
                        app.popover = None;
                        cx.notify();
                        return;
                    }
                    if key == "backspace" {
                        if let Some(pop) = app.popover.as_mut() {
                            pop.query.pop();
                        }
                        app.schedule_search(cx);
                        cx.notify();
                        return;
                    }
                    if key == "down" {
                        if let Some(pop) = app.popover.as_mut() {
                            pop.selected = pop.selected.saturating_add(1);
                        }
                        cx.notify();
                        return;
                    }
                    if key == "up" {
                        if let Some(pop) = app.popover.as_mut() {
                            pop.selected = pop.selected.saturating_sub(1);
                        }
                        cx.notify();
                        return;
                    }
                    if key == "enter" {
                        let chosen = app.popover.as_ref().and_then(|pop| {
                            if !pop.query.trim().is_empty() {
                                pop.results.get(pop.selected).cloned().map(Ok)
                            } else {
                                let mut keys = Vec::new();
                                if app.here.is_some() {
                                    keys.push(HERE.to_string());
                                }
                                for p in places_of(&app.state) {
                                    keys.push(p.id);
                                }
                                keys.get(pop.selected).cloned().map(Err)
                            }
                        });
                        if let Some(c) = chosen {
                            match c {
                                Ok(place) => app.choose_search_result(place, cx),
                                Err(key) => app.choose_saved_place(key, cx),
                            }
                        }
                        return;
                    }
                    if let Some(ch) = ev.keystroke.key_char.as_deref() {
                        if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
                            if let Some(pop) = app.popover.as_mut() {
                                if pop.query.chars().count() < 60 {
                                    pop.query.push_str(ch);
                                }
                            }
                            app.schedule_search(cx);
                            cx.notify();
                        }
                    }
                    return;
                }

                if key == "escape" {
                    if app.menu.is_some() {
                        app.menu = None;
                        cx.notify();
                    } else {
                        app.reset_to_now(cx);
                    }
                    return;
                }

                let Some(bars) = app.day.as_ref().map(|d| d.bars) else {
                    return;
                };
                let by = match key {
                    "right" | "up" => Some(1.0),
                    "left" | "down" => Some(-1.0),
                    "pageup" => Some(3.0),
                    "pagedown" => Some(-3.0),
                    "home" => Some(-app.springs.target),
                    "end" => Some(bars.saturating_sub(1) as f64 - app.springs.target),
                    _ => None,
                };
                if let Some(delta) = by {
                    let whole = app.springs.travel(
                        app.springs.target + delta,
                        SpringMode::Glide,
                        app.day_before,
                        app.day_after,
                        bars,
                    );
                    app.on_hour_pick(whole, 0);
                    cx.notify();
                }
            }));

        if let Some(ff) = &self.font_family {
            root = root.font_family(ff.clone());
        }

        if !self.native_decorations {
            root = root.child(self.render_titlebar(window, cx));
        }

        let mut stage = div()
            .id("stage")
            .relative()
            .flex_1()
            .w_full()
            .overflow_hidden()
            .bg(bg_ink)
            .on_mouse_down(MouseButton::Left, cx.listener(|app, ev: &MouseDownEvent, _, cx| {
                app.last_input = Instant::now();
                if app.popover.is_some() || app.menu.is_some() {
                    app.popover = None;
                    app.menu = None;
                    cx.notify();
                    return;
                }
                if let Some(prev) = app.last_click_instant {
                    if prev.elapsed() < Duration::from_millis(320) {
                        app.last_click_instant = None;
                        app.reset_to_now(cx);
                        return;
                    }
                }
                app.last_click_instant = Some(Instant::now());
                if app.day.is_none() {
                    return;
                }
                app.dragging = true;
                app.drag_from = app.springs.h;
                app.drag_at_x = ev.position.x.as_f32();
                app.springs.mode = SpringMode::Drag;
            }))
            .on_mouse_move(cx.listener(|app, ev: &MouseMoveEvent, _, cx| {
                app.last_input = Instant::now();
                if !app.dragging {
                    return;
                }
                let Some(bars) = app.day.as_ref().map(|d| d.bars) else {
                    return;
                };
                let w = app.stage_size.0.max(1.0) as f64;
                let dx = (ev.position.x.as_f32() - app.drag_at_x) as f64;
                app.drag_at_x = ev.position.x.as_f32();
                app.drag_from += (dx / w) * REACH;
                let elastic =
                    SpringState::elastic_drag(app.drag_from, app.day_before, app.day_after, bars);
                let whole = app
                    .springs
                    .travel(elastic, SpringMode::Drag, app.day_before, app.day_after, bars);
                app.on_hour_pick(whole, 0);
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|app, _, _, cx| {
                if app.dragging {
                    app.dragging = false;
                    if let Some(bars) = app.day.as_ref().map(|d| d.bars) {
                        let whole = app.springs.travel(
                            app.springs.target,
                            SpringMode::Glide,
                            app.day_before,
                            app.day_after,
                            bars,
                        );
                        app.on_hour_pick(whole, 0);
                    }
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(move |app, ev: &MouseDownEvent, _, cx| {
                app.last_input = Instant::now();
                app.popover = None;
                let px_pos = ev.position;
                app.menu = Some(MenuState {
                    x: px_pos.x.as_f32(),
                    y: (px_pos.y.as_f32() - tb_h).max(0.0),
                });
                cx.notify();
            }))
            .on_scroll(cx.listener(|app, ev: &ScrollEvent, _, cx| {
                if app.day.is_none() || app.dragging || ev.modifiers.control || app.popover.is_some() {
                    return;
                }
                let delta = match ev.delta {
                    ScrollDelta::Pixels(p) => p.y.as_f32() + p.x.as_f32(),
                    ScrollDelta::Lines(p) => (p.y + p.x) * 30.0,
                    ScrollDelta::Pages(p) => (p.y + p.x) * 180.0,
                };
                app.wheel_rolled += delta;
                let by = (app.wheel_rolled / 60.0).trunc();
                if by == 0.0 {
                    return;
                }
                app.wheel_rolled = 0.0;
                if let Some(bars) = app.day.as_ref().map(|d| d.bars) {
                    let whole = app.springs.travel(
                        app.springs.target + by.signum() as f64,
                        SpringMode::Glide,
                        app.day_before,
                        app.day_after,
                        bars,
                    );
                    app.on_hour_pick(whole, 0);
                    cx.notify();
                }
            }));

        if has_forecast {
            if let (Some(img), Some(layout), Some(day)) = (
                self.current_image.clone(),
                self.layout,
                self.day.as_ref(),
            ) {
                let draw_w = (layout.cells as f64 * layout.cell) as f32;
                let draw_h = (layout.rows as f64 * layout.cell) as f32;
                stage = stage.child(
                    canvas(
                        |_, _, _| (),
                        move |b: Bounds<Pixels>, _, window, _| {
                            let img_bounds = bounds(b.origin, size(px(draw_w), px(draw_h)));
                            let _ = window.paint_image(
                                img_bounds,
                                img_bounds,
                                Corners::default(),
                                img.clone(),
                                0,
                                false,
                            );
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(draw_w))
                    .h(px(draw_h)),
                );

                // Card words & temp overlay
                let h = self.springs.h.clamp(0.0, 23.999);
                let cell = layout.cell as f32;
                let clock = units.clock.hours();
                let hours_txt = hour_label(h, clock);
                let like_txt = condition_label(day, h, clock);
                let deg = (day.temp(h.clamp(0.0, day.bars.saturating_sub(1) as f64)) + 0.5).floor() as i64;
                let line_txt = format!("{} · {}", self.day_location, hours_txt);
                let line_sz = (cell * 11.2).max(14.0);
                let sky_sz = (cell * 8.0).max(12.0);
                let temp_sz = (cell * 23.0).max(24.0);

                stage = stage
                    .child(
                        div()
                            .absolute()
                            .left(px(cell * 11.0))
                            .top(px(cell * 8.0))
                            .max_w(px((stage_w - cell * 80.0).max(100.0)))
                            .flex()
                            .flex_col()
                            .child(self.render_halo_text(
                                line_txt,
                                HaloStyle {
                                    font_px: line_sz,
                                    weight: FontWeight::NORMAL,
                                    fg: self.tint[3],
                                    sky: sky_rgb,
                                    radius_em: 0.18,
                                    passes: 3,
                                    nowrap: false,
                                },
                            ))
                            .child(
                                div()
                                    .mt(px(cell))
                                    .child(self.render_halo_text(
                                        like_txt,
                                        HaloStyle {
                                            font_px: sky_sz,
                                            weight: FontWeight::NORMAL,
                                            fg: self.tint[3],
                                            sky: sky_rgb,
                                            radius_em: 0.18,
                                            passes: 3,
                                            nowrap: false,
                                        },
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(px(cell * 11.0))
                            .top(px(cell * 8.0))
                            .child(self.render_halo_text(
                                format!("{deg}°"),
                                HaloStyle {
                                    font_px: temp_sz,
                                    weight: FontWeight::LIGHT,
                                    fg: self.tint[3],
                                    sky: sky_rgb,
                                    radius_em: 0.06,
                                    passes: 2,
                                    nowrap: true,
                                },
                            )),
                    )
                    .child(self.render_days(layout, cx));
            }
        } else {
            let key = self.place_key();
            let err = self.current_error().map(|s| s.to_string());
            let empty_msg: AnyElement = match (key, err) {
                (None, _) => div()
                    .flex()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("empty-add-place")
                            .underline()
                            .text_color(rgb(INK))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(|app, ev: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                app.open_places(ev.position.x.as_f32(), ev.position.y.as_f32());
                                cx.notify();
                            }))
                            .child("Add a place"),
                    )
                    .child("to see its weather.")
                    .into_any_element(),
                (Some(k_retry), Some(msg)) => div()
                    .flex()
                    .gap(px(4.0))
                    .child(format!("{msg}."))
                    .child(
                        div()
                            .id("empty-retry")
                            .underline()
                            .text_color(rgb(INK))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                                cx.stop_propagation();
                                app.refresh_key(&k_retry, true, cx);
                                cx.notify();
                            }))
                            .child("Try again"),
                    )
                    .into_any_element(),
                (Some(_), None) => div().child("Asking Open-Meteo…").into_any_element(),
            };
            stage = stage.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(rgba(INK, 0.74))
                    .child(empty_msg),
            );
        }

        if self.popover.is_some() {
            stage = stage.child(self.render_popover(stage_w, stage_h, cx));
        }
        if self.menu.is_some() {
            stage = stage.child(self.render_context_menu(stage_w, stage_h, cx));
        }

        root.child(stage)
    }
}
