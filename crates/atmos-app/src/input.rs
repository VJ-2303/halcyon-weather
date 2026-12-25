use std::time::{Duration, Instant};

use atmos_core::settings::{places_of, HERE};
use atmos_print::{SpringMode, SpringState, REACH};
use gpui_kit::{
    Context, KeyDownEvent, MouseDownEvent, MouseMoveEvent, ScrollDelta, ScrollEvent, Window,
};

use crate::app::WeatherApp;
use crate::menu::MenuState;
use crate::toolbar::track_frac;

impl WeatherApp {
    pub(crate) fn handle_key_down(
        &mut self,
        ev: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_input = Instant::now();
        let key = ev.keystroke.key.as_str();

        // Popover handles keys first (matches panel.js Escape ordering).
        if self.popover.is_some() {
            match key {
                "escape" => {
                    self.popover = None;
                    cx.notify();
                }
                "backspace" => {
                    if let Some(pop) = self.popover.as_mut() {
                        pop.query.pop();
                    }
                    self.schedule_search(cx);
                    cx.notify();
                }
                "down" => {
                    if let Some(pop) = self.popover.as_mut() {
                        let max_idx = if !pop.query.trim().is_empty() {
                            pop.results.len()
                        } else {
                            usize::from(self.here.is_some()) + places_of(&self.state).len()
                        }
                        .saturating_sub(1);
                        pop.selected = (pop.selected + 1).min(max_idx);
                    }
                    cx.notify();
                }
                "up" => {
                    if let Some(pop) = self.popover.as_mut() {
                        pop.selected = pop.selected.saturating_sub(1);
                    }
                    cx.notify();
                }
                "enter" => {
                    let chosen = self.popover.as_ref().and_then(|pop| {
                        if !pop.query.trim().is_empty() {
                            pop.results.get(pop.selected).cloned().map(Ok)
                        } else {
                            let mut keys = Vec::new();
                            if self.here.is_some() {
                                keys.push(HERE.to_string());
                            }
                            for p in places_of(&self.state) {
                                keys.push(p.id);
                            }
                            keys.get(pop.selected).cloned().map(Err)
                        }
                    });
                    if let Some(c) = chosen {
                        match c {
                            Ok(place) => self.choose_search_result(place, cx),
                            Err(k) => self.choose_saved_place(k, cx),
                        }
                    }
                }
                _ => {
                    if let Some(ch) = ev.keystroke.key_char.as_deref() {
                        if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
                            if let Some(pop) = self.popover.as_mut() {
                                if pop.query.chars().count() < 60 {
                                    pop.query.push_str(ch);
                                }
                            }
                            self.schedule_search(cx);
                            cx.notify();
                        }
                    }
                }
            }
            return;
        }

        // No global keyboard shortcuts: outside the Places search field,
        // keys do nothing. Scrubbing is mouse-only (timeline slider,
        // prev/next buttons, wheel, scene drag).
    }

    /// Scrub the scene to a day-relative hour (shared by the timeline
    /// slider, prev/next buttons, mouse wheel, and scene drag).
    pub(crate) fn scrub_to(&mut self, rel_hour: f64, cx: &mut Context<Self>) {
        let Some(bars) = self.scene_host.day.as_ref().map(|d| d.bars) else {
            return;
        };
        self.last_input = Instant::now();
        let whole = self.scene_host.springs.travel(
            rel_hour,
            SpringMode::Glide,
            self.scene_host.day_before,
            self.scene_host.day_after,
            bars,
        );
        self.on_hour_pick(whole, 0);
        cx.notify();
    }

    pub(crate) fn step_hour(&mut self, delta: f64, cx: &mut Context<Self>) {
        let target = self.scene_host.springs.target;
        self.scrub_to(target + delta, cx);
    }

    fn scrub_to_window_x(&mut self, win_w: f32, x: f32, cx: &mut Context<Self>) {
        let Some(bars) = self.scene_host.day.as_ref().map(|d| d.bars) else {
            return;
        };
        if bars <= 1 {
            return;
        }
        let rel = track_frac(win_w, x) * (bars - 1) as f64;
        self.scrub_to(rel, cx);
    }

    pub(crate) fn handle_track_down(
        &mut self,
        ev: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        self.scrubbing = true;
        let win_w = self.scene_host.stage_size.0;
        self.scrub_to_window_x(win_w, ev.position.x.as_f32(), cx);
    }

    pub(crate) fn handle_scrub_move(
        &mut self,
        ev: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.scrubbing {
            return;
        }
        let win_w = self.scene_host.stage_size.0;
        self.scrub_to_window_x(win_w, ev.position.x.as_f32(), cx);
    }

    pub(crate) fn handle_scrub_up(&mut self, cx: &mut Context<Self>) {
        if self.scrubbing {
            self.scrubbing = false;
            cx.notify();
        }
    }

    pub(crate) fn handle_stage_left_down(
        &mut self,
        ev: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_input = Instant::now();
        if self.popover.is_some() || self.menu.is_some() {
            self.popover = None;
            self.menu = None;
            cx.notify();
            return;
        }
        if let Some(prev) = self.last_click_instant {
            if prev.elapsed() < Duration::from_millis(320) {
                self.last_click_instant = None;
                self.reset_to_now(cx);
                return;
            }
        }
        self.last_click_instant = Some(Instant::now());
        if self.scene_host.day.is_none() {
            return;
        }
        self.dragging = true;
        self.drag_from = self.scene_host.springs.h;
        self.drag_at_x = ev.position.x.as_f32();
        self.scene_host.springs.mode = SpringMode::Drag;
    }

    pub(crate) fn handle_stage_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_input = Instant::now();
        if !self.dragging {
            return;
        }
        let Some(bars) = self.scene_host.day.as_ref().map(|d| d.bars) else {
            return;
        };
        let dx = (ev.position.x.as_f32() - self.drag_at_x) as f64;
        if dx == 0.0 {
            return;
        }
        let w = self.scene_host.stage_size.0.max(1.0) as f64;
        self.drag_at_x = ev.position.x.as_f32();
        self.drag_from += (dx / w) * REACH;
        let elastic = SpringState::elastic_drag(
            self.drag_from,
            self.scene_host.day_before,
            self.scene_host.day_after,
            bars,
        );
        let whole = self.scene_host.springs.travel(
            elastic,
            SpringMode::Drag,
            self.scene_host.day_before,
            self.scene_host.day_after,
            bars,
        );
        self.on_hour_pick(whole, 0);
        cx.notify();
    }

    pub(crate) fn handle_stage_left_up(&mut self, cx: &mut Context<Self>) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        if let Some(bars) = self.scene_host.day.as_ref().map(|d| d.bars) {
            let whole = self.scene_host.springs.travel(
                self.scene_host.springs.target,
                SpringMode::Glide,
                self.scene_host.day_before,
                self.scene_host.day_after,
                bars,
            );
            self.on_hour_pick(whole, 0);
        }
        cx.notify();
    }

    pub(crate) fn handle_stage_right_down(
        &mut self,
        ev: &MouseDownEvent,
        tb_h: f32,
        cx: &mut Context<Self>,
    ) {
        self.last_input = Instant::now();
        self.popover = None;
        self.menu = Some(MenuState {
            x: ev.position.x.as_f32(),
            y: (ev.position.y.as_f32() - tb_h).max(0.0),
        });
        cx.notify();
    }

    pub(crate) fn handle_stage_scroll(
        &mut self,
        ev: &ScrollEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scene_host.day.is_none()
            || self.dragging
            || ev.modifiers.control
            || self.popover.is_some()
        {
            return;
        }
        let delta = match ev.delta {
            ScrollDelta::Pixels(p) => p.y.as_f32() + p.x.as_f32(),
            ScrollDelta::Lines(p) => (p.y + p.x) * 30.0,
            ScrollDelta::Pages(p) => (p.y + p.x) * 180.0,
        };
        self.wheel_rolled += delta;
        let by = (self.wheel_rolled / 60.0).trunc();
        if by == 0.0 {
            return;
        }
        self.wheel_rolled = 0.0;
        self.step_hour(by.signum() as f64, cx);
    }
}
