use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use halcyon_core::forecast::{day_at, hour_at, Forecast, Place};
use halcyon_core::location::current_location;
use halcyon_core::scheduler::{now_ms, Scheduler};
use halcyon_core::settings::{
    home_key, kept_for, place_for, places_of, shown_key, ForecastEntry, HereLocation, SavedState,
    PLACES_MAX,
};
use halcyon_core::storage::{load_forecasts, load_state, save_forecasts, save_state};
use halcyon_core::units::{system_locale, to_temperature, units_of, TempUnit, Units};
use halcyon_print::{from_weather_code, Day, DayOptions, HourSpec, Rgb};
use gpui_kit::{
    bounds, canvas, div, prelude::*, px, size, svg, AnyElement, Bounds, Context, Corners,
    FocusHandle,
    FontWeight, MouseButton, MouseDownEvent, Pixels, SharedString, Window,
};

use crate::days::render_days;
use crate::settings::render_settings;
use crate::popover::{render_popover, PopoverState};
use crate::scene_host::SceneHost;
use crate::theme::{resolve_font_family, rgb, rgba, INK, SURFACE};

pub(crate) const HOUR_MS: f64 = 3_600_000.0;
pub(crate) const IDLE_MS: u64 = 60_000;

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
pub(crate) struct Pick {
    pub hour: usize,
    pub day: usize,
}

pub struct WeatherApp {
    pub(crate) font_family: Option<String>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) locale: String,
    pub(crate) state: SavedState,
    pub(crate) forecasts: BTreeMap<String, ForecastEntry>,
    pub(crate) here: Option<HereLocation>,
    pub(crate) scheduler: Scheduler,
    pub(crate) pick: Option<Pick>,
    pub(crate) scene_host: SceneHost,
    pub(crate) in_flight: Vec<String>,
    pub(crate) last_input: Instant,
    pub(crate) last_click_instant: Option<Instant>,
    pub(crate) timer_armed: bool,
    pub(crate) dragging: bool,
    pub(crate) drag_from: f64,
    pub(crate) drag_at_x: f32,
    pub(crate) wheel_rolled: f32,
    pub(crate) popover: Option<PopoverState>,
    pub(crate) show_settings: bool,
}

impl WeatherApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, open_settings: bool) -> Self {
        let state = load_state();
        let forecasts = load_forecasts();
        let here = current_location();
        let locale = system_locale();
        let all_fonts = cx.text_system().all_font_names();
        let font_family = resolve_font_family(&all_fonts);
        let reduced_motion = std::env::var("HALCYON_REDUCED_MOTION")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let mut app = Self {
            font_family,
            focus_handle,
            locale,
            state,
            forecasts,
            here,
            scheduler: Scheduler::new(),
            pick: None,
            scene_host: SceneHost::new(window.scale_factor(), reduced_motion),
            in_flight: Vec::new(),
            last_input: Instant::now(),
            last_click_instant: None,
            timer_armed: false,
            dragging: false,
            drag_from: 0.0,
            drag_at_x: 0.0,
            wheel_rolled: 0.0,
            popover: None,
            show_settings: open_settings,
        };

        app.sync_day_from_state();
        app.tick_refresh(cx, false);
        app.spawn_periodic_tick(cx);
        app
    }

    pub(crate) fn units(&self) -> Units {
        units_of(self.state.units.as_ref(), &self.locale)
    }

    pub(crate) fn place_key(&self) -> Option<String> {
        shown_key(&self.state, self.here.as_ref())
    }

    pub(crate) fn current_forecast(&self) -> Option<&Forecast> {
        let key = self.place_key()?;
        kept_for(&self.forecasts, Some(&key))?.forecast.as_ref()
    }

    pub(crate) fn current_error(&self) -> Option<&str> {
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

    pub(crate) fn sync_day_from_state(&mut self) {
        let units = self.units();
        let Some(key) = self.place_key() else {
            self.pick = None;
            self.scene_host.clear_day();
            return;
        };
        let Some(place) = place_for(&key, &self.state, self.here.as_ref()) else {
            self.pick = None;
            self.scene_host.clear_day();
            return;
        };
        let Some(forecast) =
            kept_for(&self.forecasts, Some(&key)).and_then(|k| k.forecast.as_ref())
        else {
            self.scene_host.clear_day();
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
        let (index, day_idx) = match self.pick {
            Some(p) => (p.hour, p.day),
            None => (live_hour, today),
        };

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
            .filter(|c| {
                c.map(|v| from_weather_code(v as i32).0 == "snow")
                    .unwrap_or(false)
            })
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
        let fresh = self.scene_host.day.is_none();
        if key_sig != self.scene_host.day_key {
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
            self.scene_host.set_day(day, key_sig);
        }
        self.scene_host.day_before = before;
        self.scene_host.day_after = after;
        self.scene_host.day_location = place.name;
        self.scene_host
            .sync_spring_target(index.saturating_sub(from) as f64, fresh);
    }

    pub(crate) fn on_hour_pick(&mut self, hour: usize, day_delta: isize) {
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

    pub(crate) fn reset_to_now(&mut self, cx: &mut Context<Self>) {
        if self.pick.is_none() || self.popover.is_some() {
            return;
        }
        self.pick = None;
        self.sync_day_from_state();
        cx.notify();
    }

    pub(crate) fn save_and_sync(&mut self, cx: &mut Context<Self>) {
        let _ = save_state(&self.state);
        self.sync_day_from_state();
        cx.notify();
    }

    pub(crate) fn open_places(&mut self, x: f32, y: f32) {
        if self.popover.is_some() {
            self.popover = None;
            return;
        }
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

    pub(crate) fn choose_saved_place(&mut self, key: String, cx: &mut Context<Self>) {
        self.popover = None;
        self.pick = None;
        self.state.shown = Some(key.clone());
        self.save_and_sync(cx);
        self.refresh_key(&key, false, cx);
    }

    pub(crate) fn choose_search_result(&mut self, place: Place, cx: &mut Context<Self>) {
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

    pub(crate) fn remove_place(&mut self, id: &str, cx: &mut Context<Self>) {
        self.state.places = places_of(&self.state)
            .into_iter()
            .filter(|p| p.id != id)
            .collect();
        if self.state.shown.as_deref() == Some(id) {
            self.state.shown = home_key(&self.state, self.here.as_ref());
        }
        // Keep the popover selection in bounds after the list shrinks.
        if let Some(pop) = self.popover.as_mut() {
            pop.selected = 0;
        }
        let _ = self
            .scheduler
            .prune(&self.state, self.here.as_ref(), &mut self.forecasts);
        let _ = save_forecasts(&self.forecasts);
        self.save_and_sync(cx);
    }

    fn schedule_rest_timer(&mut self, rain: f64, cx: &mut Context<Self>) {
        if self.timer_armed || self.scene_host.reduced_motion() {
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

    fn render_halo_text(&self, text: &str, style: HaloStyle) -> AnyElement {
        let r = (style.font_px * style.radius_em).max(1.0);
        let halo_alpha = if style.passes >= 3 { 0.24 } else { 0.30 };
        let halo_col = rgba(style.sky, halo_alpha);
        let mut container = div().relative();
        if style.nowrap {
            container = container.whitespace_nowrap();
        }
        let rings: &[(f32, f32)] = if style.passes >= 3 {
            &[
                (1.0, 0.0),
                (-1.0, 0.0),
                (0.0, 1.0),
                (0.0, -1.0),
                (0.7, 0.7),
                (-0.7, 0.7),
                (0.7, -0.7),
                (-0.7, -0.7),
                (0.5, 0.0),
                (-0.5, 0.0),
                (0.0, 0.5),
                (0.0, -0.5),
            ]
        } else {
            &[
                (1.0, 0.0),
                (-1.0, 0.0),
                (0.0, 1.0),
                (0.0, -1.0),
                (0.7, 0.7),
                (-0.7, 0.7),
                (0.7, -0.7),
                (-0.7, -0.7),
            ]
        };
        let owned = SharedString::from(text.to_string());
        for &(ox, oy) in rings {
            let mut layer = div()
                .absolute()
                .left(px(ox * r))
                .top(px(oy * r))
                .text_size(px(style.font_px))
                .font_weight(style.weight)
                .text_color(halo_col)
                .child(owned.clone());
            if style.nowrap {
                layer = layer.whitespace_nowrap();
            }
            container = container.child(layer);
        }
        let mut top = div()
            .relative()
            .text_size(px(style.font_px))
            .font_weight(style.weight)
            .text_color(rgb(style.fg))
            .child(owned);
        if style.nowrap {
            top = top.whitespace_nowrap();
        }
        container.child(top).into_any_element()
    }

    fn render_empty_state(&self, cx: &mut Context<Self>) -> AnyElement {
        let key = self.place_key();
        let err = self.current_error().map(|s| s.to_string());
        let body: AnyElement = match (key, err) {
            (None, _) => div()
                .flex()
                .gap(px(4.0))
                .child(
                    div()
                        .id("empty-add-place")
                        .underline()
                        .text_color(rgb(INK))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|app, ev: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                app.open_places(ev.position.x.as_f32(), ev.position.y.as_f32());
                                cx.notify();
                            }),
                        )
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
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |app, _, _, cx| {
                                cx.stop_propagation();
                                app.refresh_key(&k_retry, true, cx);
                                cx.notify();
                            }),
                        )
                        .child("Try again"),
                )
                .into_any_element(),
            (Some(_), None) => div().child("Asking Open-Meteo…").into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.0))
            .text_color(rgba(INK, 0.74))
            .child(body)
            .into_any_element()
    }
}

impl Render for WeatherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let win_w = viewport.width.as_f32();
        let win_h = viewport.height.as_f32();
        // No app chrome at all: native (Omarchy/Hyprland) decorations come
        // from the window manager, and the artwork fills the whole window.
        // The only in-app control is a small floating gear (bottom-right).
        let stage_w = win_w.max(1.0);
        let stage_h = win_h.max(1.0);
        let dpr = window.scale_factor();

        self.scene_host.update_viewport(stage_w, stage_h, dpr);
        if let Some(step) = self.scene_host.step_and_render(window) {
            if let Some((new_h, delta)) = step.turn_event {
                self.drag_from -= delta as f64 * 24.0;
                self.on_hour_pick(new_h, delta);
            }
            if step.needs_raf {
                window.request_animation_frame();
            } else {
                self.schedule_rest_timer(step.rain_level, cx);
            }
        }

        let clock = self.units().clock.hours();
        self.scene_host.ensure_labels(clock);

        let bg_ink = rgb(self.scene_host.tint[0]);
        let fg_ink = rgb(self.scene_host.tint[3]);
        let sky_rgb = self.scene_host.tint[4];

        let mut root = div()
            .id("weather-root")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_ink)
            .text_color(fg_ink)
            .overflow_hidden()
            .on_key_down(cx.listener(Self::handle_key_down));

        if let Some(ff) = &self.font_family {
            root = root.font_family(ff.clone());
        }

        let mut stage = div()
            .id("stage")
            .relative()
            .flex_1()
            .w_full()
            .overflow_hidden()
            .bg(bg_ink)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::handle_stage_left_down))
            .on_mouse_move(cx.listener(Self::handle_stage_mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| app.handle_stage_left_up(cx)),
            )
            .on_scroll(cx.listener(Self::handle_stage_scroll));

        if self.show_settings {
            stage = stage.child(render_settings(self, cx));
        } else if let (Some(img), Some(layout)) = (
            self.scene_host.current_image.clone(),
            self.scene_host.layout,
        ) {
            let draw_w = (layout.cells as f64 * layout.cell) as f32;
            let draw_h = (layout.rows as f64 * layout.cell) as f32;
            let cell = layout.cell as f32;
            let line_sz = (cell * 11.2).max(14.0);
            let sky_sz = (cell * 8.0).max(12.0);
            let temp_sz = (cell * 23.0).max(24.0);

            stage = stage
                .child(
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
                )
                .child(
                    div()
                        .absolute()
                        .left(px(cell * 11.0))
                        .top(px(cell * 8.0))
                        .max_w(px((stage_w - cell * 80.0).max(100.0)))
                        .flex()
                        .flex_col()
                        .child(self.render_halo_text(
                            &self.scene_host.labels.line_txt,
                            HaloStyle {
                                font_px: line_sz,
                                weight: FontWeight::NORMAL,
                                fg: self.scene_host.tint[3],
                                sky: sky_rgb,
                                radius_em: 0.18,
                                passes: 3,
                                nowrap: false,
                            },
                        ))
                        .child(div().mt(px(cell)).child(self.render_halo_text(
                            &self.scene_host.labels.like_txt,
                            HaloStyle {
                                font_px: sky_sz,
                                weight: FontWeight::NORMAL,
                                fg: self.scene_host.tint[3],
                                sky: sky_rgb,
                                radius_em: 0.18,
                                passes: 3,
                                nowrap: false,
                            },
                        ))),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(cell * 11.0))
                        .top(px(cell * 8.0))
                        .child(self.render_halo_text(
                            &self.scene_host.labels.temp_txt,
                            HaloStyle {
                                font_px: temp_sz,
                                weight: FontWeight::LIGHT,
                                fg: self.scene_host.tint[3],
                                sky: sky_rgb,
                                radius_em: 0.06,
                                passes: 2,
                                nowrap: true,
                            },
                        )),
                )
                .child(render_days(self, layout, cx));
        } else {
            stage = stage.child(self.render_empty_state(cx));
        }

        if self.popover.is_some() {
            stage = stage.child(render_popover(self, stage_w, stage_h, cx));
        }

        // The one and only chrome: a small frosted gear floating over the
        // artwork's dark foreground (bottom-right), opening Settings.
        let gear_active = self.show_settings;
        stage = stage.child(
            div()
                .id("settings-gear")
                .absolute()
                .right(px(14.0))
                .bottom(px(14.0))
                .w(px(38.0))
                .h(px(38.0))
                .rounded(px(19.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .bg(if gear_active {
                    rgba(INK, 0.22)
                } else {
                    rgba(SURFACE, 0.5)
                })
                .border_1()
                .border_color(rgba(INK, 0.16))
                .hover(|s| s.bg(rgba(SURFACE, 0.78)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|app, _, _, cx| {
                        cx.stop_propagation();
                        app.show_settings = !app.show_settings;
                        app.popover = None;
                        cx.notify();
                    }),
                )
                .child(
                    svg()
                        .path("icons/settings.svg")
                        .w(px(18.0))
                        .h(px(18.0))
                        .text_color(rgba(INK, 0.92)),
                ),
        );

        root.child(stage)
    }
}
