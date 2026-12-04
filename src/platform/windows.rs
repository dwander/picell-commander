//! [`super`] 의 Windows 구현 — 화면 공간은 물리 px.

use super::magnet;
use gpui::{App, Bounds, DisplayId, Pixels, Point, Window, point, px, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAK, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint,
    MonitorFromRect,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, SM_CXPADDEDBORDER, SM_CYSIZEFRAME, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPos, USER_DEFAULT_SCREEN_DPI, WM_MOVING, WM_NCDESTROY,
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

fn to_bounds(r: RECT) -> Bounds<Pixels> {
    Bounds::new(
        point(px(r.left as f32), px(r.top as f32)),
        size(px((r.right - r.left) as f32), px((r.bottom - r.top) as f32)),
    )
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

fn monitor_info(monitor: HMONITOR) -> Option<MONITORINFO> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool().then_some(info)
}

pub fn work_area_at(at: Point<Pixels>) -> Option<Bounds<Pixels>> {
    let monitor = unsafe { MonitorFromPoint(to_point(at), MONITOR_DEFAULTTONEAREST) };
    monitor_info(monitor).map(|info| to_bounds(info.rcWork))
}

/// 작업 공간 좌표의 원점 — 주 모니터 작업 영역 왼쪽 위(주 모니터는 화면 공간 (0,0) 을 품는다).
fn workspace_origin() -> Point<Pixels> {
    work_area_at(Point::default()).map_or_default(|area| area.origin)
}

/// GPUI 가 여는 창 자리·복원 자리의 원점이 실제 내용 왼쪽 위보다 얼마나 아래인가(물리 px).
///
/// GPUI 는 창 틀과 내용의 크기 차이(창을 만들 때 잰다)를 위아래 반씩 나눠 그 자리를 셈한다. 이 앱 창(타이틀바를 감춘 창)은
/// 위 테두리가 없고 아래에만 크기 조절 테두리가 있어, GPUI 가 말하는 원점은 실제 내용보다 아래 테두리 절반만큼 아래다
/// (`set_bounds` 의 4px 어긋남과 같은 것). 좌우 테두리는 같아 어긋나지 않는다. 두께는 GPUI 와 같은 시스템 값으로 셈한다.
fn gpui_origin_shift(scale: f32) -> Point<Pixels> {
    let dpi = (scale * USER_DEFAULT_SCREEN_DPI as f32).round() as u32;
    let bottom = unsafe { GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
    point(px(0.), px((bottom / 2) as f32))
}

pub fn gpui_window_origin(origin: Point<Pixels>, scale: f32) -> Point<Pixels> {
    (origin + gpui_origin_shift(scale) - workspace_origin()) / scale
}

/// GPUI 의 복원 자리는 `rcNormalPosition`(작업 공간 물리 px)에서 셈한 내용 자리를 그 창의 배율로 나눈 값이다
/// ([`gpui_origin_shift`] 만큼 아래).
pub fn restore_on_screen(window: &Window, restore: Point<Pixels>, _display: Bounds<Pixels>) -> Point<Pixels> {
    let scale = window.scale_factor();
    restore * scale + workspace_origin() - gpui_origin_shift(scale)
}

pub fn display_frame(id: DisplayId) -> Option<Bounds<Pixels>> {
    // gpui_windows 의 `DisplayId` 는 `HMONITOR` 값 그대로다.
    let monitor = HMONITOR(u64::from(id) as *mut core::ffi::c_void);
    monitor_info(monitor).map(|info| to_bounds(info.rcMonitor))
}

pub fn gpui_display_at(point: Point<Pixels>, cx: &App) -> Option<DisplayId> {
    // 모니터는 OS 에 물리 px 로 묻는다 — GPUI 모니터 좌표("물리 px ÷ 그 모니터 배율")는 배율이 섞이면 모니터끼리 겹친다
    // (100% 모니터 0..2560 과 그 오른쪽 150% 모니터 1707..3413). 그걸로 고르면 150% 모니터에 놓은 탭 창이 100% 모니터의
    // 기본 자리에 열렸다가 옮겨지며 1.5배로 커졌다. gpui_windows 의 `DisplayId` 는 `HMONITOR` 값 그대로다.
    let monitor = unsafe { MonitorFromPoint(to_point(point), MONITOR_DEFAULTTONULL) };
    let wanted = monitor.0 as u64;
    cx.displays().into_iter().map(|display| display.id()).find(|&id| u64::from(id) == wanted)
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

/// Windows 는 옮긴 창을 OS 가 되밀지 않아 붙잡지 않는다.
pub fn release_move_hold(_window: &Window) {}

/// 이 앱이 거는 서브클래스는 하나뿐 — 같은 창에 두 번 걸어도 덮어쓰기라 겹치지 않는다.
const SUBCLASS_ID: usize = 1;

pub fn install_edge_magnet(window: &Window) {
    if let Some(hwnd) = hwnd(window) {
        // 실패해도 자석만 없을 뿐 창은 그대로 돈다.
        let _ = unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0) };
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _ref_data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        // 창이 사라지기 전에 떼어 낸다 (서브클래스 규칙).
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID) };
    }
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if msg != WM_MOVING {
        return result;
    }
    // lParam = 이번 이동에서 OS 가 놓으려는 창 사각형. 고친 값대로 놓인다.
    if let Some(proposed) = unsafe { (lparam.0 as *mut RECT).as_mut() } {
        magnetize_proposed(hwnd, proposed);
    }
    // "처리했다" — WM_MOVING 의 약속된 반환값.
    LRESULT(1)
}

/// `WM_MOVING` 의 제안 사각형을 자석에 맞춰 민다. 최대화된 창은 OS 몫이라 건너뛴다.
fn magnetize_proposed(hwnd: HWND, proposed: &mut RECT) {
    if unsafe { IsZoomed(hwnd) }.as_bool() {
        return;
    }
    let (Some(window), Some(frame)) = (window_rect(hwnd), visible_frame(hwnd)) else {
        return;
    };
    // 제안 사각형도 투명 테두리를 품고 있다 — 지금 창의 테두리 두께만큼 걷어 보이는 사각형으로.
    let visible = RECT {
        left: proposed.left + (frame.left - window.left),
        top: proposed.top + (frame.top - window.top),
        right: proposed.right - (window.right - frame.right),
        bottom: proposed.bottom - (window.bottom - frame.bottom),
    };
    let shift = to_point(magnet_shift(hwnd, visible));
    proposed.left += shift.x;
    proposed.right += shift.x;
    proposed.top += shift.y;
    proposed.bottom += shift.y;
}

/// 눈에 보이는 창 사각형 `visible` 을 자석이 얼마나 미는가.
fn magnet_shift(hwnd: HWND, visible: RECT) -> Point<Pixels> {
    // 창이 가장 많이 걸친 모니터 — 옆 모니터로 넘어가는 중이면 넘어간 쪽이 이기는 순간 바뀐다.
    let monitor = unsafe { MonitorFromRect(&visible, MONITOR_DEFAULTTONEAREST) };
    let Some(info) = monitor_info(monitor) else {
        return Point::default();
    };
    let dpi = match unsafe { GetDpiForWindow(hwnd) } {
        0 => USER_DEFAULT_SCREEN_DPI,
        dpi => dpi,
    };
    let attract = (magnet::ATTRACT_DISTANCE * dpi as f32 / USER_DEFAULT_SCREEN_DPI as f32).round();
    magnet::shift(to_bounds(visible), &[to_bounds(info.rcMonitor), to_bounds(info.rcWork)], attract)
}

pub fn magnetize(window: &Window, origin: Point<Pixels>) -> Point<Pixels> {
    let Some(hwnd) = hwnd(window) else {
        return origin;
    };
    let Some(frame) = visible_frame(hwnd) else {
        return origin;
    };
    let mut client = POINT::default();
    if !unsafe { ClientToScreen(hwnd, &mut client) }.as_bool() {
        return origin;
    }
    // 내용 왼쪽 위가 `origin` 에 놓였을 때의 보이는 사각형.
    let target = to_point(origin);
    let (dx, dy) = (target.x - client.x, target.y - client.y);
    let visible =
        RECT { left: frame.left + dx, top: frame.top + dy, right: frame.right + dx, bottom: frame.bottom + dy };
    origin + magnet_shift(hwnd, visible)
}

fn window_rect(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok().map(|()| rect)
}

/// 눈에 보이는 창 사각형. 창 사각형은 좌·우·아래에 투명한 크기 조절 테두리를 품고 있어서 그대로 맞추면 보이는 변이
/// 몇 px 안쪽에 뜬다. 못 읽으면 창 사각형 그대로.
fn visible_frame(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    let read = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        )
    };
    if read.is_ok() { Some(rect) } else { window_rect(hwnd) }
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
