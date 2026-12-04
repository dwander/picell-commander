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

pub fn display_frame(_id: DisplayId) -> Option<Bounds<Pixels>> {
    None
}

/// 화면 공간 그대로 — GPUI 가 연 뒤 옮기는 창이라([`super::OPENS_ELSEWHERE_THEN_MOVES`]) 처음 자리는 맞출 것이 없다.
pub fn gpui_window_origin(origin: Point<Pixels>, scale: f32) -> Point<Pixels> {
    origin / scale
}

/// GPUI 창 좌표는 그 창이 있는 모니터의 왼쪽 위가 원점이다.
pub fn restore_on_screen(_window: &Window, restore: Point<Pixels>, display: Bounds<Pixels>) -> Point<Pixels> {
    display.origin + restore
}

pub fn gpui_display_at(_point: Point<Pixels>, _cx: &App) -> Option<DisplayId> {
    None
}

pub fn move_window(window: &mut Window, origin: Point<Pixels>, _cx: &App) {
    let size = window.bounds().size;
    window.set_bounds(Bounds::new(origin, size));
}

pub fn release_move_hold(_window: &Window) {}

pub fn install_edge_magnet(_window: &Window) {}

pub fn magnetize(_window: &Window, origin: Point<Pixels>) -> Point<Pixels> {
    origin
}

pub fn set_cloaked(_window: &Window, _cloaked: bool) {}

pub fn set_overlay(_window: &Window) {}

pub fn is_on_screen(_window: &Window) -> bool {
    true
}
