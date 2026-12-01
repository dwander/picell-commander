//! [`super`] 의 Windows 구현 — 화면 공간은 물리 px.

use gpui::{App, Bounds, DisplayId, Pixels, Point, Window, point, px, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DWMWA_CLOAKED, DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsIconic, IsWindowVisible, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    USER_DEFAULT_SCREEN_DPI,
};
use windows::core::BOOL;

fn hwnd(window: &Window) -> Option<HWND> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return None;
    };
    Some(HWND(handle.hwnd.get() as *mut core::ffi::c_void))
}

fn to_point(p: Point<Pixels>) -> POINT {
    POINT { x: p.x.as_f32().round() as i32, y: p.y.as_f32().round() as i32 }
}

pub fn screen_scale(window: &Window) -> f32 {
    window.scale_factor()
}

/// GPUI 창 원점(물리 px ÷ 창 배율)에 배율을 곱하면 내용 왼쪽 위의 물리 px 다.
pub fn content_origin(window: &Window) -> Point<Pixels> {
    window.bounds().origin * window.scale_factor()
}

pub fn pointer_screen(window: &Window, event_position: Point<Pixels>) -> Point<Pixels> {
    // 마우스 메시지 좌표는 꺼낼 때의 창 자리 기준이라 창을 옮기는 중에도 맞는다.
    super::to_screen(window, event_position)
}

pub fn display_scale_at(point: Point<Pixels>) -> f32 {
    let monitor = unsafe { MonitorFromPoint(to_point(point), MONITOR_DEFAULTTONEAREST) };
    let (mut dpi_x, mut dpi_y) = (0, 0);
    match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) } {
        Ok(()) if dpi_x > 0 => dpi_x as f32 / USER_DEFAULT_SCREEN_DPI as f32,
        _ => 1.0,
    }
}

pub fn work_area_at(at: Point<Pixels>) -> Option<Bounds<Pixels>> {
    let monitor = unsafe { MonitorFromPoint(to_point(at), MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return None;
    }
    let r = info.rcWork;
    Some(Bounds::new(
        point(px(r.left as f32), px(r.top as f32)),
        size(px((r.right - r.left) as f32), px((r.bottom - r.top) as f32)),
    ))
}

pub fn gpui_display_at(point: Point<Pixels>, cx: &App) -> Option<DisplayId> {
    // GPUI 모니터 좌표는 "물리 px ÷ 그 모니터 배율" 이다.
    let anchor = point / display_scale_at(point);
    cx.displays().into_iter().find(|display| display.bounds().contains(&anchor)).map(|display| display.id())
}

pub fn move_window(window: &mut Window, origin: Point<Pixels>, cx: &App) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let target = to_point(origin);
    cx.foreground_executor()
        .spawn(async move {
            let mut frame = RECT::default();
            let mut client = POINT::default();
            unsafe {
                if GetWindowRect(hwnd, &mut frame).is_err() || !ClientToScreen(hwnd, &mut client).as_bool() {
                    return;
                }
                // 창 틀 왼쪽 위 ↔ 내용 왼쪽 위 차이 — 커스텀 타이틀바 창은 보이지 않는 크기 조절 테두리가 있다.
                let (inset_x, inset_y) = (client.x - frame.left, client.y - frame.top);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    target.x - inset_x,
                    target.y - inset_y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        })
        .detach();
}

pub fn set_cloaked(window: &Window, cloaked: bool) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let value = BOOL::from(cloaked);
    // 실패해도(구형 DWM) 창이 보이는 채로 남을 뿐이다 — 끌기 자체는 계속된다.
    let _ = unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, (&raw const value).cast(), size_of::<BOOL>() as u32)
    };
}

pub fn set_overlay(_window: &Window) {}

pub fn is_on_screen(window: &Window) -> bool {
    let Some(hwnd) = hwnd(window) else {
        return false;
    };
    let mut cloaked = 0u32;
    let cloaked = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32)
    }
    .is_ok_and(|()| cloaked != 0);
    unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && !cloaked }
}
