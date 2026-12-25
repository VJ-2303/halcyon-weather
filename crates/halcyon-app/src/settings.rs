use halcyon_core::conditions::condition;
use halcyon_core::settings::{kept_for, places_of, HERE};
use halcyon_core::units::{temperature, units_to_value, ClockFormat, TempUnit};
use gpui_kit::{
    div, prelude::*, px, svg, AnyElement, Context, FontWeight, MouseButton, MouseDownEvent,
    SharedString,
};

use crate::app::WeatherApp;
use crate::icons::color_icon_element;
use crate::theme::{rgb, rgba, INK, SURFACE};

type ClickFn = Box<dyn Fn(&mut WeatherApp, &mut Context<WeatherApp>) + 'static>;

fn section_title(text: &str) -> AnyElement {
    div()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(INK, 0.5))
        .child(text.to_string())
        .into_any_element()
}

fn card(child: AnyElement) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(12.0))
        .bg(rgba(INK, 0.05))
        .border_1()
        .border_color(rgba(INK, 0.08))
        .p(px(14.0))
        .child(child)
        .into_any_element()
}

fn segmented<F, G>(
    cx: &mut Context<WeatherApp>,
    id_prefix: &str,
    left: &str,
    right: &str,
    left_active: bool,
    on_left: F,
    on_right: G,
) -> AnyElement
where
    F: Fn(&mut WeatherApp, &mut Context<WeatherApp>) + 'static,
    G: Fn(&mut WeatherApp, &mut Context<WeatherApp>) + 'static,
{
    let seg = |cx: &mut Context<WeatherApp>,
               id: String,
               label: &str,
               active: bool,
               f: ClickFn|
     -> AnyElement {
        div()
            .id(SharedString::from(id))
            .flex_1()
            .py(px(6.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .text_size(px(13.0))
            .text_color(if active { rgb(INK) } else { rgba(INK, 0.55) })
            .bg(if active {
                rgba(INK, 0.16)
            } else {
                rgba(INK, 0.0)
            })
            .hover(|s| s.bg(rgba(INK, 0.1)).text_color(rgb(INK)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    f(app, cx);
                }),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(label.to_string()),
            )
            .into_any_element()
    };

    div()
        .flex()
        .gap(px(4.0))
        .p(px(4.0))
        .rounded(px(10.0))
        .bg(rgba(INK, 0.06))
        .child(seg(
            cx,
            format!("{id_prefix}-l"),
            left,
            left_active,
            Box::new(on_left),
        ))
        .child(seg(
            cx,
            format!("{id_prefix}-r"),
            right,
            !left_active,
            Box::new(on_right),
        ))
        .into_any_element()
}

fn pref_row(
    label: &str,
    sub: &str,
    control: AnyElement,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(16.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(rgb(INK))
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgba(INK, 0.5))
                        .child(sub.to_string()),
                ),
        )
        .child(div().w(px(180.0)).child(control))
        .into_any_element()
}

fn link_row<F>(
    cx: &mut Context<WeatherApp>,
    id: &str,
    icon: &str,
    label: &str,
    on_click: F,
) -> AnyElement
where
    F: Fn(&mut WeatherApp, &mut Context<WeatherApp>) + 'static,
{
    div()
        .id(SharedString::from(id.to_string()))
        .w_full()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .cursor_pointer()
        .text_size(px(13.0))
        .text_color(rgba(INK, 0.85))
        .hover(|s| s.bg(rgba(INK, 0.09)).text_color(rgb(INK)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |app, _, _, cx| {
                cx.stop_propagation();
                on_click(app, cx);
            }),
        )
        .child(
            svg()
                .path(icon.to_string())
                .w(px(16.0))
                .h(px(16.0))
                .text_color(rgba(INK, 0.6)),
        )
        .child(div().flex_1().child(label.to_string()))
        .child(div().text_color(rgba(INK, 0.4)).child("›"))
        .into_any_element()
}

/// Full settings page (replaces the scene stage while open).
/// Standard sections: Units, Places, About.
pub fn render_settings(app: &WeatherApp, cx: &mut Context<WeatherApp>) -> AnyElement {
    let units = app.units();
    let active_key = app.place_key();
    let error = app.current_error().map(|s| s.to_string());

    // ---- Units card -------------------------------------------------------
    let temp_seg = segmented(
        cx,
        "set-temp",
        "°C",
        "°F",
        units.temperature == TempUnit::C,
        |app, cx| {
            let mut u = app.units();
            u.temperature = TempUnit::C;
            app.state.units = Some(units_to_value(u));
            app.save_and_sync(cx);
        },
        |app, cx| {
            let mut u = app.units();
            u.temperature = TempUnit::F;
            app.state.units = Some(units_to_value(u));
            app.save_and_sync(cx);
        },
    );
    let clock_seg = segmented(
        cx,
        "set-clock",
        "24-hour",
        "12-hour",
        units.clock == ClockFormat::H24,
        |app, cx| {
            let mut u = app.units();
            u.clock = ClockFormat::H24;
            app.state.units = Some(units_to_value(u));
            app.save_and_sync(cx);
        },
        |app, cx| {
            let mut u = app.units();
            u.clock = ClockFormat::H12;
            app.state.units = Some(units_to_value(u));
            app.save_and_sync(cx);
        },
    );
    let units_card = card(
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(pref_row("Temperature", "Units for all temperatures", temp_seg))
            .child(div().h(px(1.0)).bg(rgba(INK, 0.07)))
            .child(pref_row("Clock format", "How hours are shown", clock_seg))
            .into_any_element(),
    );

    // ---- Places card ------------------------------------------------------
    let mut items: Vec<(String, String, String, bool)> = Vec::new();
    if let Some(h) = &app.here {
        items.push((
            HERE.to_string(),
            h.label.clone().unwrap_or_else(|| "Your location".into()),
            "Your location".into(),
            false,
        ));
    }
    for p in places_of(&app.state) {
        items.push((p.id, p.name, p.sub, true));
    }

    let places_count = items.len();
    let mut places_col = div().flex().flex_col().gap(px(2.0));
    if items.is_empty() {
        places_col = places_col.child(
            div()
                .px(px(10.0))
                .py(px(8.0))
                .text_size(px(12.5))
                .text_color(rgba(INK, 0.5))
                .child("No places yet."),
        );
    }
    for (key, name, sub, removable) in items {
        let is_on = active_key.as_deref() == Some(key.as_str());
        let row_key = key.clone();
        let cur = kept_for(&app.forecasts, Some(&key))
            .and_then(|k| k.forecast.as_ref())
            .map(|f| f.current.clone());
        let mut row = div()
            .id(SharedString::from(format!("set-place-{key}")))
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .bg(if is_on {
                rgba(INK, 0.1)
            } else {
                rgba(INK, 0.0)
            })
            .hover(|s| s.bg(rgba(INK, 0.07)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    app.choose_saved_place(row_key.clone(), cx);
                }),
            )
            .child(
                div()
                    .w(px(16.0))
                    .text_size(px(12.0))
                    .text_color(rgb(INK))
                    .child(if is_on { "●" } else { "" }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(rgb(INK))
                            .truncate()
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgba(INK, 0.5))
                            .truncate()
                            .child(sub),
                    ),
            );
        if let Some(cur) = cur {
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
                    .id(SharedString::from(format!("set-rem-{key}")))
                    .w(px(24.0))
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .text_color(rgba(INK, 0.5))
                    .hover(|s| s.text_color(rgb(crate::theme::NEGATIVE)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.remove_place(&rem_id, cx);
                        }),
                    )
                    .child(
                        svg()
                            .path("icons/close.svg")
                            .w(px(11.0))
                            .h(px(11.0))
                            .text_color(rgba(INK, 0.6)),
                    ),
            );
        }
        places_col = places_col.child(row);
    }

    let places_card = card(
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(places_col)
            .child(
                div()
                    .id("set-add-place")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgba(INK, 0.14))
                    .text_size(px(13.0))
                    .text_color(rgba(INK, 0.85))
                    .hover(|s| s.bg(rgba(INK, 0.09)).text_color(rgb(INK)))
                    .on_mouse_down(
                        MouseButton::Left,
                        // Anchor the popup at the click (previously hardcoded
                        // to the top-left corner of the window).
                        cx.listener(|app, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            app.open_places(
                                ev.position.x.as_f32(),
                                ev.position.y.as_f32(),
                            );
                            cx.notify();
                        }),
                    )
                    .child(div().text_size(px(16.0)).child("+"))
                    .child("Add or remove places…"),
            )
            .into_any_element(),
    );

    // ---- About card -------------------------------------------------------
    let mut about_col = div().flex().flex_col().gap(px(2.0));
    if let Some(key) = active_key.clone() {
        about_col = about_col.child(link_row(
            cx,
            "set-refresh",
            "icons/menu-refresh.svg",
            "Refresh forecast",
            move |app, cx| {
                app.refresh_key(&key, true, cx);
                cx.notify();
            },
        ));
    }
    if let Some(err) = error {
        about_col = about_col.child(
            div()
                .px(px(10.0))
                .py(px(6.0))
                .text_size(px(12.0))
                .text_color(rgba(INK, 0.5))
                .child(err),
        );
    }
    let about_card = card(
        about_col
            .child(link_row(
                cx,
                "set-om",
                "icons/menu-forecast.svg",
                "Weather by Open-Meteo",
                |_, cx| cx.open_url("https://open-meteo.com/"),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(8.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgba(INK, 0.85))
                            .child("Version"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgba(INK, 0.5))
                            .child(env!("CARGO_PKG_VERSION")),
                    ),
            )
            .into_any_element(),
    );

    let header = div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .id("settings-back")
                .flex()
                .items_center()
                .gap(px(4.0))
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .text_size(px(13.0))
                .text_color(rgba(INK, 0.85))
                .hover(|s| s.bg(rgba(INK, 0.1)).text_color(rgb(INK)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|app, _, _, cx| {
                        cx.stop_propagation();
                        app.show_settings = false;
                        cx.notify();
                    }),
                )
                .child(div().text_size(px(16.0)).child("‹"))
                .child("Back"),
        )
        .child(
            div()
                .text_size(px(19.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(INK))
                .child("Settings"),
        );

    let body = div()
        .w_full()
        .max_w(px(600.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(header)
        .child(section_title("Units"))
        .child(units_card)
        .child(section_title(&format!("Places · {places_count}")))
        .child(places_card)
        .child(section_title("About"))
        .child(about_card);

    div()
        .id("settings-page")
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .bg(rgb(SURFACE))
        .overflow_y_scroll()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .px(px(24.0))
                .py(px(28.0))
                .child(body),
        )
        .into_any_element()
}
