//! OS 별 창 조작 façade (규칙 12) — 호출부는 cfg 를 모른다.
//!
//! ## 화면 공간
//! 창을 넘나드는 탭 끌기는 여러 창의 위치를 **한 좌표계**에서 견줘야 한다. GPUI 의 창 좌표(`Window::bounds`)는 그 좌표계가
//! 아니다 — Windows 는 "물리 px ÷ 그 창의 배율"(배율이 다른 모니터의 창끼리 못 견준다), macOS 는 **창이 있는 화면 기준**
//! (모니터가 둘이면 화면마다 원점이 다르다, 맥 세션 실측). 그래서 앱 안에서 화면 위치는 **화면 공간**으로 다룬다:
//! - Windows: 물리 px (가상 화면 원점 기준).
//! - macOS: 포인트, 주 화면 왼쪽 위가 원점이고 y 가 아래로 커진다 — AppKit 의 전역 좌표(왼쪽 아래 원점, y 위로)를
//!   주 화면 높이로 뒤집은 것. GPUI 를 거치지 않고 NSWindow·NSScreen 에서 직접 읽는다.

use gpui::{App, Bounds, DisplayId, Pixels, Point, Window};

/// 이 창의 논리 좌표를 화면 공간 길이로 옮기는 배율(Windows 창 배율, macOS 1).
pub fn screen_scale(window: &Window) -> f32 {
    imp::screen_scale(window)
}

/// 창 내용 좌표 → 화면 공간.
pub fn to_screen(window: &Window, position: Point<Pixels>) -> Point<Pixels> {
    imp::content_origin(window) + position * screen_scale(window)
}

/// 화면 공간 → 창 내용 좌표 ([`to_screen`] 의 역).
pub fn from_screen(window: &Window, point: Point<Pixels>) -> Point<Pixels> {
    (point - imp::content_origin(window)) / screen_scale(window)
}

/// 마우스 이벤트가 난 자리의 화면 공간 좌표.
///
/// macOS 는 이벤트의 창 기준 위치가 **이벤트가 생길 때의** 창 자리 기준이라, 끌기 중에 창을 옮기면(탭 하나짜리 창 끌기)
/// 옛 자리 기준 위치 + 새 창 원점이 되어 옮긴 만큼 어긋나고, 그만큼 또 옮기는 되먹임으로 창이 커서에서 달아났다(맥 세션 실측).
/// 그래서 macOS 는 커서 자리를 창과 무관하게 OS 에서 읽는다. 단 자동화 인스턴스의 가상 입력은 OS 커서가 아니므로 이벤트 좌표를 쓴다.
pub fn pointer_screen(window: &Window, event_position: Point<Pixels>) -> Point<Pixels> {
    imp::pointer_screen(window, event_position)
}

/// 화면 공간 점이 있는(없으면 가장 가까운) 모니터의 배율 — 거기 창을 열거나 옮길 때 논리 크기를 화면 공간으로 옮긴다.
pub fn display_scale_at(point: Point<Pixels>) -> f32 {
    imp::display_scale_at(point)
}

/// 화면 공간 점이 있는(없으면 가장 가까운) 모니터의 작업 영역(작업 표시줄·메뉴 막대·Dock 뺀 자리) — 화면 공간.
pub fn work_area_at(point: Point<Pixels>) -> Option<Bounds<Pixels>> {
    imp::work_area_at(point)
}

/// 화면 공간 점에 창을 열 때 GPUI 에 알려 줄 모니터. 없으면 GPUI 기본(주 모니터)에 연 뒤 [`move_window`] 로 옮긴다.
///
/// Windows 는 배율이 다른 모니터로 옮기면 창이 그 비율만큼 커지므로(GPUI `fast::initial_placement`) 처음부터 그 모니터에 연다.
/// macOS 는 포인트 크기가 모니터를 옮겨도 그대로라 옮기기로 충분하다 — GPUI 의 맥 모니터 좌표는 원점이 모두 (0,0) 이라 고를 수도 없다.
pub fn gpui_display_at(point: Point<Pixels>, cx: &App) -> Option<DisplayId> {
    imp::gpui_display_at(point, cx)
}

/// 창 내용의 왼쪽 위를 화면 공간 `origin` 에 둔다(크기는 그대로).
///
/// GPUI 의 `set_bounds` 는 Windows 에서 위 테두리만큼(4px) 어긋나고 macOS 에서는 화면 기준이라, 창을 직접 옮긴다.
/// 옮기기는 지금 이벤트 처리가 끝난 뒤에 한다 — 창을 옮기면 OS 가 그 창의 이동 알림을 곧바로 보내는데, 지금 그 창을
/// 빌려 쓰는 중이라 GPUI 가 받지 못한다(GPUI 의 `set_bounds` 도 같은 이유로 미룬다).
pub fn move_window(window: &mut Window, origin: Point<Pixels>, cx: &App) {
    imp::move_window(window, origin, cx);
}

/// 창을 **살려 둔 채** 화면에서 감추거나 되돌린다.
///
/// 탭 끌기는 끌기를 시작한 창이 마우스를 붙잡고(Windows `SetCapture`, macOS 는 누른 창이 끌기 이벤트를
/// 계속 받는다) 끝까지 이벤트를 받아야 한다. 창을 숨기거나(`SW_HIDE`·`orderOut`) 닫으면 그 흐름이 끊기므로,
/// 감추기는 화면 합성 단계에서만 한다.
/// - Windows: DWM 클로킹(`DWMWA_CLOAK`) — USER32 에게는 여전히 보이는 창이라 마우스 캡처가 유지된다.
/// - macOS: 창 알파 0.
pub fn set_cloaked(window: &Window, cloaked: bool) {
    imp::set_cloaked(window, cloaked);
}

/// 창이 마우스 입력을 받지 않고 아래로 흘려보내게 한다 — 커서 바로 밑을 따라다니는 고스트.
///
/// Windows 는 누른 창이 마우스를 캡처해 고스트로 가는 입력이 없으니 할 일이 없다. macOS 는 커서 밑의 고스트 패널이
/// 뗌을 가로채 끌기가 끝나지 않고 고스트가 남은 적이 있다(맥 세션 실측, 2회 중 1회).
pub fn set_click_through(window: &Window) {
    imp::set_click_through(window);
}

/// 창이 지금 화면에 보이는가 — 최소화됐거나 다른 가상 데스크톱(Windows 는 셸이 클로킹한다, macOS 는 다른
/// Space)에 있으면 아니다. 사용자가 볼 수 없는 창의 탭줄에 탭을 넣지 않으려고 쓴다.
pub fn is_on_screen(window: &Window) -> bool {
    imp::is_on_screen(window)
}

#[cfg(target_os = "windows")]
mod imp {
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

    pub fn set_click_through(_window: &Window) {}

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
}

#[cfg(target_os = "macos")]
mod imp {
    use gpui::{App, Bounds, DisplayId, Pixels, Point, Window, point, px, size};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    fn ns_window(window: &Window) -> Option<*mut AnyObject> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return None;
        };
        let view = handle.ns_view.as_ptr().cast::<AnyObject>();
        let ns_window: *mut AnyObject = unsafe { msg_send![view, window] };
        (!ns_window.is_null()).then_some(ns_window)
    }

    /// 화면 목록 — 첫 화면이 주 화면(메뉴 막대가 있는 화면, AppKit 전역 좌표의 원점)이다.
    fn screens() -> Vec<*mut AnyObject> {
        unsafe {
            let list: *mut AnyObject = msg_send![class!(NSScreen), screens];
            if list.is_null() {
                return Vec::new();
            }
            let count: usize = msg_send![list, count];
            (0..count).map(|i| msg_send![list, objectAtIndex: i]).collect()
        }
    }

    /// 주 화면 높이 — AppKit 전역 좌표(y 위로)를 화면 공간(y 아래로)으로 뒤집는 기준.
    fn primary_height() -> f64 {
        let Some(&screen) = screens().first() else {
            return 0.0;
        };
        let frame: NSRect = unsafe { msg_send![screen, frame] };
        frame.size.height
    }

    /// AppKit 사각형(전역, y 위로) → 화면 공간 사각형(y 아래로).
    fn flip(rect: NSRect, primary_height: f64) -> Bounds<Pixels> {
        let top = primary_height - (rect.origin.y + rect.size.height);
        Bounds::new(
            point(px(rect.origin.x as f32), px(top as f32)),
            size(px(rect.size.width as f32), px(rect.size.height as f32)),
        )
    }

    pub fn screen_scale(_window: &Window) -> f32 {
        1.0
    }

    /// 투명 타이틀바 + 전체 크기 콘텐츠 뷰라 창 틀 왼쪽 위 = 내용 왼쪽 위다.
    pub fn content_origin(window: &Window) -> Point<Pixels> {
        let Some(ns_window) = ns_window(window) else {
            return window.bounds().origin;
        };
        let frame: NSRect = unsafe { msg_send![ns_window, frame] };
        flip(frame, primary_height()).origin
    }

    pub fn pointer_screen(window: &Window, event_position: Point<Pixels>) -> Point<Pixels> {
        if crate::dev_automation::enabled() {
            return super::to_screen(window, event_position);
        }
        let location: NSPoint = unsafe { msg_send![class!(NSEvent), mouseLocation] };
        point(px(location.x as f32), px((primary_height() - location.y) as f32))
    }

    pub fn display_scale_at(_point: Point<Pixels>) -> f32 {
        1.0
    }

    pub fn work_area_at(at: Point<Pixels>) -> Option<Bounds<Pixels>> {
        let primary = primary_height();
        let mut nearest: Option<(f32, Bounds<Pixels>)> = None;
        for screen in screens() {
            let frame = flip(unsafe { msg_send![screen, frame] }, primary);
            let visible = flip(unsafe { msg_send![screen, visibleFrame] }, primary);
            if frame.contains(&at) {
                return Some(visible);
            }
            let center = frame.center();
            let distance = (center.x - at.x).as_f32().hypot((center.y - at.y).as_f32());
            if nearest.is_none_or(|(d, _)| distance < d) {
                nearest = Some((distance, visible));
            }
        }
        nearest.map(|(_, visible)| visible)
    }

    pub fn gpui_display_at(_point: Point<Pixels>, _cx: &App) -> Option<DisplayId> {
        None
    }

    pub fn move_window(window: &mut Window, origin: Point<Pixels>, cx: &App) {
        let Some(ns_window) = ns_window(window) else {
            return;
        };
        // 창이 그사이 닫혀도 포인터가 살아 있게 붙잡아 둔다.
        let Some(ns_window) = (unsafe { Retained::retain(ns_window) }) else {
            return;
        };
        let top_left = NSPoint::new(origin.x.as_f32() as f64, primary_height() - origin.y.as_f32() as f64);
        cx.foreground_executor()
            .spawn(async move {
                let _: () = unsafe { msg_send![&*ns_window, setFrameTopLeftPoint: top_left] };
            })
            .detach();
    }

    pub fn set_cloaked(window: &Window, cloaked: bool) {
        let alpha: f64 = if cloaked { 0.0 } else { 1.0 };
        if let Some(ns_window) = ns_window(window) {
            let _: () = unsafe { msg_send![ns_window, setAlphaValue: alpha] };
        }
    }

    pub fn set_click_through(window: &Window) {
        if let Some(ns_window) = ns_window(window) {
            let _: () = unsafe { msg_send![ns_window, setIgnoresMouseEvents: Bool::YES] };
        }
    }

    pub fn is_on_screen(window: &Window) -> bool {
        let Some(ns_window) = ns_window(window) else {
            return false;
        };
        unsafe {
            let visible: Bool = msg_send![ns_window, isVisible];
            let active_space: Bool = msg_send![ns_window, isOnActiveSpace];
            let minimized: Bool = msg_send![ns_window, isMiniaturized];
            visible.as_bool() && active_space.as_bool() && !minimized.as_bool()
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod imp {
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

    pub fn set_click_through(_window: &Window) {}

    pub fn is_on_screen(_window: &Window) -> bool {
        true
    }
}
