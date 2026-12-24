use gpui_kit::{div, prelude::*, px, svg, FontWeight, MouseButton, Window};

use crate::theme::{rgb, rgba, CLOSE_HOVER, INK, SURFACE, TITLEBAR_HEIGHT_PX};

/// Exact `38 px` Atmos CSD titlebar (`atmos-desktop/core/css/panel.css`).
pub fn render_titlebar(window: &Window) -> impl IntoElement {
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
