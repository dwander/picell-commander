//! [`super`] 의 그 밖의 OS 구현 — GPUI 좌표를 그대로 쓰고, 할 수 없는 일은 하지 않는다.

use gpui::{App, Bounds, DisplayId, Pixels, Point, Window};

pub fn screen_scale(_window: &Window) -> f32 {
    1.0
}

pub fn content_origin(window: &Window) -> Point<Pixels> {
    window.bounds().origin
}

pub fn pointer_screen(window: &Window, event_position: Point<Pixels>) -> Point<Pixels> {
    super::to_screen(window, event_position)
}

pub fn display_scale_at(_point: Point<Pixels>) -> f32 {
    1.0
}

pub fn work_area_at(_point: Point<Pixels>) -> Option<Bounds<Pixels>> {
    None
}

pub fn gpui_display_at(_point: Point<Pixels>, _cx: &App) -> Option<DisplayId> {
    None
}

pub fn move_window(window: &mut Window, origin: Point<Pixels>, _cx: &App) {
    let size = window.bounds().size;
    window.set_bounds(Bounds::new(origin, size));
}

pub fn set_cloaked(_window: &Window, _cloaked: bool) {}

pub fn set_overlay(_window: &Window) {}

pub fn is_on_screen(_window: &Window) -> bool {
    true
}
