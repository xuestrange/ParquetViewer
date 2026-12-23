//! Compact, shared window chrome while retaining AppKit's native window behavior.
//!
//! Use `Some(options(title))` when opening a window with this toolbar.
//! AppKit handles the traffic lights and `drag_region` starts window drags.

use gpui::{
    Div, MouseButton, SharedString, Stateful, TitlebarOptions, Window, div, point, prelude::*, px,
    rgb,
};

use crate::theme::{self, Colors};

pub const HEIGHT: f32 = 36.;
const TRAFFIC_LIGHT_INSET: f32 = 72.;

/// Let the toolbar draw behind the native titlebar controls.
pub fn options(title: Option<SharedString>) -> TitlebarOptions {
    TitlebarOptions {
        title,
        appears_transparent: true,
        traffic_light_position: Some(point(px(14.), px(11.))),
    }
}

/// AppKit handles fullscreen controls in its own titlebar above the toolbar.
pub fn leading_inset(window: &Window) -> f32 {
    if cfg!(target_os = "macos") && !window.is_fullscreen() {
        TRAFFIC_LIGHT_INSET
    } else {
        0.
    }
}

pub fn bar(dark: bool, window: &Window) -> Stateful<Div> {
    let c = Colors::new(dark);
    div()
        .id("window-chrome")
        .h(px(HEIGHT))
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(2.))
        .px_2()
        .pl(px(8. + leading_inset(window)))
        .bg(rgb(c.bar))
        .text_color(rgb(if window.is_window_active() {
            c.text
        } else {
            c.muted
        }))
        .border_b_1()
        .border_color(rgb(c.border))
        .occlude()
}

/// Main windows keep a stable color ordinal; owned Peeks share the same one.
/// Ordinary foregrounds and controls remain the shared semantic theme colors.
pub fn bar_with_tint(dark: bool, window: &Window, ordinal: u64) -> Stateful<Div> {
    bar(dark, window).bg(rgb(theme::window_tint(ordinal, dark)))
}

pub fn drag_region() -> Stateful<Div> {
    div()
        .id("window-drag-region")
        .h_full()
        .flex_1()
        .on_mouse_down(MouseButton::Left, |event, window, cx| {
            cx.stop_propagation();
            if event.click_count == 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
}
