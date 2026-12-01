//! OS 별 창 조작 façade (규칙 12) — 호출부는 cfg 를 모른다.
//!
//! ## 화면 공간
//! 창을 넘나드는 탭 끌기는 여러 창의 위치를 **한 좌표계**에서 견줘야 한다. GPUI 의 창 좌표(`Window::bounds`)는
//! Windows 에서 "물리 px ÷ 그 창의 배율" 이라, 배율이 다른 모니터에 있는 두 창의 값은 서로 견줄 수 없다.
//! 그래서 앱 안에서 화면 위치는 **화면 공간**으로 다룬다:
//! - Windows: 물리 px.
//! - macOS: 포인트 — 이미 모든 화면에 걸친 한 좌표계다.

use gpui::{App, Pixels, Point, Window};

/// 이 창의 논리 좌표를 화면 공간으로 옮기는 배율.
pub fn screen_scale(window: &Window) -> f32 {
    imp::screen_scale(window)
}

/// 창 내용 좌표 → 화면 공간.
pub fn to_screen(window: &Window, position: Point<Pixels>) -> Point<Pixels> {
    (window.bounds().origin + position) * screen_scale(window)
}

/// 화면 공간 → 창 내용 좌표 ([`to_screen`] 의 역).
pub fn from_screen(window: &Window, point: Point<Pixels>) -> Point<Pixels> {
    point / screen_scale(window) - window.bounds().origin
}

/// 화면 공간 점이 있는(없으면 가장 가까운) 모니터의 배율 — 거기 창을 열거나 옮길 때 논리 크기를 화면 공간으로 옮긴다.
pub fn display_scale_at(point: Point<Pixels>) -> f32 {
    imp::display_scale_at(point)
}

/// 창 내용의 왼쪽 위를 화면 공간 `origin` 에 둔다(크기는 그대로).
///
/// GPUI 의 `set_bounds` 는 Windows 에서 위 테두리만큼(4px) 어긋나게 놓아서, 창 틀과 내용의 차이를 그 자리에서
/// 재어 직접 옮긴다. 옮기기는 지금 이벤트 처리가 끝난 뒤에 한다 — 창을 옮기면 OS 가 그 창의 이동 메시지를
/// 곧바로 보내는데, 지금 그 창을 빌려 쓰는 중이라 GPUI 가 받지 못한다(GPUI 의 `set_bounds` 도 같은 이유로 미룬다).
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

/// 창이 지금 화면에 보이는가 — 최소화됐거나 다른 가상 데스크톱(Windows 는 셸이 클로킹한다, macOS 는 다른
/// Space)에 있으면 아니다. 사용자가 볼 수 없는 창의 탭줄에 탭을 넣지 않으려고 쓴다.
pub fn is_on_screen(window: &Window) -> bool {
    imp::is_on_screen(window)
}

#[cfg(target_os = "windows")]
mod imp {
    use gpui::{App, Pixels, Point, Window};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DWMWA_CLOAKED, DwmGetWindowAttribute, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{ClientToScreen, MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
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

    pub fn screen_scale(window: &Window) -> f32 {
        window.scale_factor()
    }

    pub fn display_scale_at(point: Point<Pixels>) -> f32 {
        let point = POINT { x: point.x.as_f32().round() as i32, y: point.y.as_f32().round() as i32 };
        let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
        let (mut dpi_x, mut dpi_y) = (0, 0);
        match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) } {
            Ok(()) if dpi_x > 0 => dpi_x as f32 / USER_DEFAULT_SCREEN_DPI as f32,
            _ => 1.0,
        }
    }

    pub fn move_window(window: &mut Window, origin: Point<Pixels>, cx: &App) {
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        let (x, y) = (origin.x.as_f32().round() as i32, origin.y.as_f32().round() as i32);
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
                        x - inset_x,
                        y - inset_y,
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
    use gpui::{App, Bounds, Pixels, Point, Window};
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};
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

    pub fn screen_scale(_window: &Window) -> f32 {
        1.0
    }

    pub fn display_scale_at(_point: Point<Pixels>) -> f32 {
        1.0
    }

    pub fn move_window(window: &mut Window, origin: Point<Pixels>, _cx: &App) {
        // 투명 타이틀바라 내용 = 창 틀이고, 포인트 좌표가 화면 공간 그대로다.
        let size = window.bounds().size;
        window.set_bounds(Bounds::new(origin, size));
    }

    pub fn set_cloaked(window: &Window, cloaked: bool) {
        let alpha: f64 = if cloaked { 0.0 } else { 1.0 };
        if let Some(ns_window) = ns_window(window) {
            unsafe {
                let _: () = msg_send![ns_window, setAlphaValue: alpha];
            }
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
    use gpui::{App, Bounds, Pixels, Point, Window};

    pub fn screen_scale(_window: &Window) -> f32 {
        1.0
    }

    pub fn display_scale_at(_point: Point<Pixels>) -> f32 {
        1.0
    }

    pub fn move_window(window: &mut Window, origin: Point<Pixels>, _cx: &App) {
        let size = window.bounds().size;
        window.set_bounds(Bounds::new(origin, size));
    }

    pub fn set_cloaked(_window: &Window, _cloaked: bool) {}

    pub fn is_on_screen(_window: &Window) -> bool {
        true
    }
}
