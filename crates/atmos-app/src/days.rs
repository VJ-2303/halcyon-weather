use std::time::Instant;

use atmos_core::conditions::condition;
use atmos_core::forecast::{day_at, hour_at};
use atmos_core::scheduler::now_ms;
use atmos_core::units::{temperature, weekday};
use atmos_print::{fit_days, pixel_icon_size, Layout};
use gpui_kit::{div, prelude::*, px, AnyElement, Context, FontWeight, MouseButton, SharedString};

use crate::app::{Pick, WeatherApp, HOUR_MS};
use crate::icons::ink_icon_element;
use crate::theme::rgb;

/// Responsive day strip matching `src/ui/rows.js` & `assets/panel.css`.
pub fn render_days(app: &WeatherApp, layout: Layout, cx: &mut Context<WeatherApp>) -> AnyElement {
    let Some(forecast) = app.current_forecast() else {
        return div().into_any_element();
    };
    let now = now_ms();
    let Some(today) = day_at(&forecast.daily, now) else {
        return div().into_any_element();
    };
    let chosen = app.pick.map(|p| p.day).unwrap_or(today);
    let units = app.units();
    let cell = layout.cell as f32;
    let pad_x = cell * 6.0;
    let days_h = layout.days_height_px as f32;
    let font_sz = (cell * 4.9).clamp(11.0, 17.0);
    let show_low = days_h > 104.0;
    let show_icon = days_h > 78.0;
    let icon_px = pixel_icon_size(app.scene_host.dpr as f64) as f32;
    let days_w = (app.scene_host.stage_size.0 - pad_x * 2.0).max(0.0);
    let fit = fit_days(days_w as f64, layout.cell);

    let ink1 = app.scene_host.tint[1];
    let ink2 = app.scene_host.tint[2];
    let ink3 = app.scene_host.tint[3];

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
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    app.last_input = Instant::now();
                    let Some(fc) = app.current_forecast() else {
                        return;
                    };
                    let today = day_at(&fc.daily, now_ms()).unwrap_or(0);
                    if app.pick.map(|p| p.day) == Some(d) || d == today {
                        app.pick = None;
                    } else if let Some(&dt) = fc.daily.time.get(d) {
                        app.pick = hour_at(&fc.hourly, dt + 14.0 * HOUR_MS)
                            .map(|h| Pick { hour: h, day: d });
                    }
                    app.sync_day_from_state();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .font_weight(if is_on {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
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
