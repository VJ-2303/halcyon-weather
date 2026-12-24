use atmos_core::settings::{places_of, HERE};
use atmos_core::units::{units_to_value, ClockFormat, TempUnit};
use gpui_kit::{div, prelude::*, px, svg, AnyElement, Context, MouseButton, SharedString};

use crate::app::WeatherApp;
use crate::theme::{rgb, rgba, INK, SURFACE};

pub struct MenuState {
    pub x: f32,
    pub y: f32,
}

/// Exact Atmos context menu (`atmos-desktop/core/css/context-menu.css` & `panel.js`).
pub fn render_context_menu(
    app: &WeatherApp,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<WeatherApp>,
) -> AnyElement {
    let Some(menu) = app.menu.as_ref() else {
        return div().into_any_element();
    };
    let menu_w = 256.0f32;
    let left = menu.x.min(win_w - menu_w - 8.0).max(8.0);
    let top = menu.y.min(win_h - 260.0).max(8.0);
    let units = app.units();
    let active_key = app.place_key();
    let error = app.current_error().map(|s| s.to_string());

    let mut places_list: Vec<(String, String)> = Vec::new();
    if let Some(h) = &app.here {
        places_list.push((
            HERE.to_string(),
            h.label.clone().unwrap_or_else(|| "Your location".into()),
        ));
    }
    for p in places_of(&app.state) {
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
                div()
                    .text_size(px(11.0))
                    .text_color(rgba(INK, 0.7))
                    .child("✓")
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
                item(
                    &format!("ctx-p-{pid}"),
                    "icons/menu-place.svg",
                    label,
                    checked,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |app, _, _, cx| {
                        cx.stop_propagation();
                        app.choose_saved_place(pid_c.clone(), cx);
                    }),
                ),
            );
        }
    }

    let (mx, my) = (menu.x, menu.y);
    panel = panel
        .child(
            item(
                "ctx-places",
                "icons/menu-places.svg",
                "Add or remove places…".into(),
                false,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    app.menu = None;
                    app.open_places(mx, my);
                    cx.notify();
                }),
            ),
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
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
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
                }),
            ),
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
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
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
                }),
            ),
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
            item(
                "ctx-refresh",
                "icons/menu-refresh.svg",
                "Refresh".into(),
                false,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    app.menu = None;
                    app.refresh_key(&key, true, cx);
                    cx.notify();
                }),
            ),
        );
    }

    panel
        .child(
            item(
                "ctx-om",
                "icons/menu-forecast.svg",
                "Weather by Open-Meteo".into(),
                false,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
                    cx.stop_propagation();
                    app.menu = None;
                    cx.open_url("https://open-meteo.com/");
                    cx.notify();
                }),
            ),
        )
        .child(
            item(
                "ctx-art",
                "icons/menu-art.svg",
                "Art by Aaditya Chowdhury".into(),
                false,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
                    cx.stop_propagation();
                    app.menu = None;
                    cx.open_url("https://chatcn.dev/docs/components/pixel-weather");
                    cx.notify();
                }),
            ),
        )
        .into_any_element()
}
