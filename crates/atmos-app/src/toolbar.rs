use atmos_core::units::{units_to_value, ClockFormat, TempUnit};
use atmos_print::hour_label;
use gpui_kit::{
    div, prelude::*, px, svg, AnyElement, Context, MouseButton, SharedString,
};

use atmos_core::settings::place_for;

use crate::app::WeatherApp;
use crate::theme::{rgb, rgba, INK, SURFACE, TIMELINE_HEIGHT_PX, TOOLBAR_HEIGHT_PX};

/// Fixed geometry of the timeline footer, shared with the mouse handlers in
/// `input.rs` so a click/drag on the track maps back to an hour without
/// needing element bounds at event time (GPUI listeners only get the
/// window-relative pointer position).
pub(crate) const TL_PAD: f32 = 12.0;
pub(crate) const TL_GAP: f32 = 8.0;
pub(crate) const TL_BTN: f32 = 32.0;
pub(crate) const TL_LABEL_W: f32 = 84.0;
const TL_THUMB: f32 = 14.0;

pub(crate) fn track_left() -> f32 {
    TL_PAD + TL_BTN + TL_GAP
}

pub(crate) fn track_width(win_w: f32) -> f32 {
    let reserved = TL_GAP + TL_BTN + TL_GAP + TL_LABEL_W + TL_PAD;
    (win_w - track_left() - reserved).max(1.0)
}

/// Fraction (0..=1) of the visible thumb travel for a window-relative x.
pub(crate) fn track_frac(win_w: f32, x: f32) -> f64 {
    let inner = (track_width(win_w) - TL_THUMB).max(1.0);
    (((x - track_left() - TL_THUMB / 2.0) / inner).clamp(0.0, 1.0)) as f64
}

fn toolbar_button<F>(
    cx: &mut Context<WeatherApp>,
    id: &str,
    label: String,
    icon: Option<&str>,
    active: bool,
    dimmed: bool,
    on_click: F,
) -> AnyElement
where
    F: Fn(&mut WeatherApp, &mut Context<WeatherApp>) + 'static,
{
    let mut btn = div()
        .id(SharedString::from(id.to_string()))
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .text_size(px(12.5))
        .text_color(rgba(INK, if dimmed { 0.4 } else { 0.88 }))
        .bg(if active {
            rgba(INK, 0.14)
        } else {
            rgba(INK, 0.0)
        })
        .hover(|s| s.bg(rgba(INK, 0.1)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |app, _, _, cx| {
                cx.stop_propagation();
                on_click(app, cx);
            }),
        );
    if let Some(icon) = icon {
        btn = btn.child(
            svg()
                .path(icon.to_string())
                .w(px(14.0))
                .h(px(14.0))
                .text_color(rgba(INK, 0.7)),
        );
    }
    btn.child(label).into_any_element()
}

/// Standard desktop toolbar: every action that used to hide behind
/// right-click / keyboard-only gestures is a visible button here.
pub fn render_toolbar(app: &WeatherApp, cx: &mut Context<WeatherApp>) -> AnyElement {
    let units = app.units();
    let place_name = app
        .place_key()
        .and_then(|k| place_for(&k, &app.state, app.here.as_ref()))
        .map(|p| p.name);
    let popover_open = app.popover.is_some();
    let live = app.pick.is_none();
    let active_key = app.place_key();

    let mut bar = div()
        .h(px(TOOLBAR_HEIGHT_PX))
        .w_full()
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(8.0))
        .bg(rgba(SURFACE, 0.88))
        .border_b_1()
        .border_color(rgba(INK, 0.07));

    bar = bar.child(toolbar_button(
        cx,
        "tb-places",
        place_name.unwrap_or_else(|| "Places".into()),
        Some("icons/menu-places.svg"),
        popover_open,
        false,
        |app, cx| {
            app.open_places(12.0, 8.0);
            cx.notify();
        },
    ));

    bar = bar.child(toolbar_button(
        cx,
        "tb-refresh",
        "Refresh".into(),
        Some("icons/menu-refresh.svg"),
        false,
        active_key.is_none(),
        move |app, cx| {
            if let Some(key) = app.place_key() {
                app.refresh_key(&key, true, cx);
            }
            cx.notify();
        },
    ));

    bar = bar.child(div().flex_1());

    bar = bar.child(toolbar_button(
        cx,
        "tb-temp",
        if units.temperature == TempUnit::C {
            "°C".into()
        } else {
            "°F".into()
        },
        Some("icons/menu-temperature.svg"),
        false,
        false,
        |app, cx| {
            let mut u = app.units();
            u.temperature = if u.temperature == TempUnit::C {
                TempUnit::F
            } else {
                TempUnit::C
            };
            app.state.units = Some(units_to_value(u));
            app.save_and_sync(cx);
        },
    ));

    bar = bar.child(toolbar_button(
        cx,
        "tb-clock",
        if units.clock == ClockFormat::H24 {
            "24h".into()
        } else {
            "12h".into()
        },
        Some("icons/menu-clock.svg"),
        false,
        false,
        |app, cx| {
            let mut u = app.units();
            u.clock = if u.clock == ClockFormat::H24 {
                ClockFormat::H12
            } else {
                ClockFormat::H24
            };
            app.state.units = Some(units_to_value(u));
            app.save_and_sync(cx);
        },
    ));

    bar = bar.child(toolbar_button(
        cx,
        "tb-now",
        "Now".into(),
        None,
        false,
        live,
        |app, cx| app.reset_to_now(cx),
    ));

    bar.into_any_element()
}

fn nav_button<F>(
    cx: &mut Context<WeatherApp>,
    id: &str,
    glyph: &str,
    dimmed: bool,
    on_click: F,
) -> AnyElement
where
    F: Fn(&mut WeatherApp, &mut Context<WeatherApp>) + 'static,
{
    div()
        .id(SharedString::from(id.to_string()))
        .w(px(TL_BTN))
        .h(px(TL_BTN))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .cursor_pointer()
        .text_size(px(20.0))
        .text_color(rgba(INK, if dimmed { 0.35 } else { 0.88 }))
        .hover(|s| s.bg(rgba(INK, 0.1)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |app, _, _, cx| {
                cx.stop_propagation();
                on_click(app, cx);
            }),
        )
        .child(glyph.to_string())
        .into_any_element()
}

/// Standard timeline footer: prev/next buttons plus a clickable/draggable
/// hour slider, so scrubbing time never requires the keyboard or an
/// undiscoverable drag on the artwork (which still works as before).
pub fn render_timeline(app: &WeatherApp, win_w: f32, cx: &mut Context<WeatherApp>) -> AnyElement {
    let day = app.scene_host.day.as_ref();
    let bars = day.map(|d| d.bars).unwrap_or(0);
    let has_day = day.is_some() && bars > 1;
    let frac = if has_day {
        (app.scene_host.springs.h / (bars - 1) as f64).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let tw = track_width(win_w);
    let inner = (tw - TL_THUMB).max(1.0);
    let thumb_cx = TL_THUMB / 2.0 + frac * inner;
    let mid = TIMELINE_HEIGHT_PX / 2.0;

    let clock = app.units().clock.hours();
    let label = match day {
        None => String::new(),
        Some(_d) if app.pick.is_none() => "Live".to_string(),
        Some(d) => hour_label(d.from + app.scene_host.springs.target, clock),
    };

    let mut track = div()
        .id("hour-track")
        .relative()
        .flex_1()
        .h_full()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|app, ev, _, cx| app.handle_track_down(ev, cx)),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(mid - 2.0))
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(rgba(INK, if has_day { 0.16 } else { 0.07 })),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(mid - 2.0))
                .w(px(thumb_cx))
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(rgba(INK, if has_day { 0.75 } else { 0.3 })),
        );

    if has_day {
        for i in 0..bars {
            let tx = TL_THUMB / 2.0 + (i as f32 / (bars - 1) as f32) * inner;
            track = track.child(
                div()
                    .absolute()
                    .left(px(tx))
                    .top(px(mid - 3.0))
                    .w(px(1.0))
                    .h(px(6.0))
                    .bg(rgba(INK, 0.28)),
            );
        }
    }

    track = track.child(
        div()
            .absolute()
            .left(px(thumb_cx - TL_THUMB / 2.0))
            .top(px(mid - TL_THUMB / 2.0))
            .w(px(TL_THUMB))
            .h(px(TL_THUMB))
            .rounded(px(TL_THUMB / 2.0))
            .bg(rgb(INK))
            .cursor_pointer(),
    );

    let label_el = if app.pick.is_some() {
        div()
            .id("hour-now")
            .w(px(TL_LABEL_W))
            .text_size(px(12.5))
            .text_color(rgba(INK, 0.88))
            .text_right()
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(INK)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
                    cx.stop_propagation();
                    app.reset_to_now(cx);
                }),
            )
            .child(label)
            .into_any_element()
    } else {
        div()
            .w(px(TL_LABEL_W))
            .text_size(px(12.5))
            .text_color(rgba(INK, 0.6))
            .text_right()
            .child(label)
            .into_any_element()
    };

    div()
        .h(px(TIMELINE_HEIGHT_PX))
        .w_full()
        .flex()
        .items_center()
        .gap(px(TL_GAP))
        .px(px(TL_PAD))
        .bg(rgba(SURFACE, 0.88))
        .border_t_1()
        .border_color(rgba(INK, 0.07))
        .child(nav_button(cx, "hour-prev", "‹", !has_day, |app, cx| {
            app.step_hour(-1.0, cx)
        }))
        .child(track)
        .child(nav_button(cx, "hour-next", "›", !has_day, |app, cx| {
            app.step_hour(1.0, cx)
        }))
        .child(label_el)
        .into_any_element()
}
