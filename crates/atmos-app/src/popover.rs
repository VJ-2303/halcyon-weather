use std::time::Instant;

use atmos_core::conditions::condition;
use atmos_core::forecast::Place;
use atmos_core::settings::{kept_for, places_of, HERE};
use atmos_core::units::temperature;
use gpui_kit::{div, prelude::*, px, svg, AnyElement, Context, MouseButton, SharedString};

use crate::app::WeatherApp;
use crate::icons::color_icon_element;
use crate::theme::{rgb, rgba, INK, NEGATIVE, SURFACE};

pub struct PopoverState {
    pub x: f32,
    pub y: f32,
    pub query: String,
    pub results: Vec<Place>,
    pub search_at: Option<Instant>,
    pub search_gen: u64,
    pub selected: usize,
    pub note: Option<String>,
}

/// Places search & management popover (`panel.js` & `assets/panel.css`).
pub fn render_popover(
    app: &WeatherApp,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<WeatherApp>,
) -> AnyElement {
    let Some(pop) = app.popover.as_ref() else {
        return div().into_any_element();
    };
    let pop_w = (320.0f32).min(win_w - 20.0).max(160.0);
    let left = pop.x.min(win_w - pop_w - 10.0).max(10.0);
    let top = pop.y.min(win_h - 300.0 - 10.0).max(10.0);
    let max_h = (440.0f32).min(win_h - top - 10.0).max(120.0);
    let words = pop.query.trim();
    let units = app.units();
    let active_key = app.place_key();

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
        // Never render a zero-child scrollable list (empty places state).
        if items.is_empty() {
            list = list.child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .text_size(px(12.5))
                    .text_color(rgba(INK, 0.5))
                    .child("No places yet — search above to add one."),
            );
        }
        for (idx, (key, name, sub, removable)) in items.into_iter().enumerate() {
            let is_on = active_key.as_deref() == Some(key.as_str()) || idx == pop.selected;
            let now_c = kept_for(&app.forecasts, Some(&key))
                .and_then(|k| k.forecast.as_ref())
                .map(|f| &f.current);
            let row_key = key.clone();
            let mut row = div()
                .id(SharedString::from(format!("prow-{key}")))
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(8.0))
                .py(px(7.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .bg(if is_on {
                    rgba(INK, 0.09)
                } else {
                    rgba(INK, 0.0)
                })
                .hover(|s| s.bg(rgba(INK, 0.09)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |app, _, _, cx| {
                        cx.stop_propagation();
                        app.choose_saved_place(row_key.clone(), cx);
                    }),
                )
                .on_mouse_move(cx.listener(move |app, _, _, cx| {
                    if let Some(pop) = app.popover.as_mut() {
                        if pop.selected != idx {
                            pop.selected = idx;
                            cx.notify();
                        }
                    }
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(INK))
                                .truncate()
                                .child(name),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgba(INK, 0.5))
                                .truncate()
                                .child(sub),
                        ),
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
                    .bg(if is_sel {
                        rgba(INK, 0.09)
                    } else {
                        rgba(INK, 0.0)
                    })
                    .hover(|s| s.bg(rgba(INK, 0.09)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.choose_search_result(p_clone.clone(), cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(move |app, _, _, cx| {
                        if let Some(pop) = app.popover.as_mut() {
                            if pop.selected != idx {
                                pop.selected = idx;
                                cx.notify();
                            }
                        }
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(INK))
                                    .truncate()
                                    .child(place.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgba(INK, 0.5))
                                    .truncate()
                                    .child(place.sub.clone()),
                            ),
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
                .border_1()
                .border_color(rgba(INK, 0.16))
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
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
                .child(if pop.query.is_empty() {
                    div().into_any_element()
                } else {
                    div()
                        .id("search-clear")
                        .w(px(22.0))
                        .h(px(22.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0))
                        .cursor_pointer()
                        .text_color(rgba(INK, 0.5))
                        .hover(|s| s.text_color(rgb(INK)).bg(rgba(INK, 0.1)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|app, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(pop) = app.popover.as_mut() {
                                    pop.query.clear();
                                    pop.selected = 0;
                                }
                                app.schedule_search(cx);
                                cx.notify();
                            }),
                        )
                        .child(
                            svg()
                                .path("icons/close.svg")
                                .w(px(11.0))
                                .h(px(11.0))
                                .text_color(rgba(INK, 0.7)),
                        )
                        .into_any_element()
                }),
        )
        .child(list)
        .into_any_element()
}
