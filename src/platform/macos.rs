//! [`super`] 의 macOS 구현 — 화면 공간은 주 화면 왼쪽 위 원점·y 아래로의 포인트. GPUI 창·모니터 좌표 대신 NSWindow·NSScreen 을 직접 읽는다.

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
    hold::requested(&ns_window, top_left);
    cx.foreground_executor()
        .spawn(async move {
            let _: () = unsafe { msg_send![&*ns_window, setFrameTopLeftPoint: top_left] };
        })
        .detach();
}

/// 앱이 옮긴 창을 AppKit 이 되밀지 못하게 붙잡는다.
///
/// 앱이 `setFrameTopLeftPoint:` 로 창을 옮기면 WindowServer 가 이동 이벤트를 돌려보내는데, 창이 두 디스플레이에 걸쳐
/// 있으면 AppKit 이 그 이벤트로 창을 원래 화면 쪽에 다시 맞춘다(`_windowMovedToRect:dueToMoveEvent:` →
/// `_setFrame:fromAdjustmentToScreen:anchorIfNeeded:animate:`). 탭으로 창·고스트를 끌어 모니터를 넘을 때 창이 옛 화면 끝이나
/// 한 걸음 전 자리로 ~130ms 마다 튀며 깜빡였고, 떼어 낸 새 창이 화면 원점 차이만큼 밀린 자리에 놓이기도 했다(맥 세션
/// 실측 — 같은 방식으로 옮기는 평범한 AppKit 창에서는 재현되지 않았다). 그런 이동은 그 알림 안에서 앱이 요청한 자리로
/// 곧바로 되돌린다 — 같은 처리 안이라 화면에 그려지지 않는다(되돌리기 전후 실측: 커서에서 벗어난 프레임 7 → 0).
///
/// 되밀기는 앱이 옮긴 직후에만 오므로 요청 뒤 `HOLD` 동안만 붙잡는다 — 그 뒤 사용자가 타이틀바로 옮기거나 크기를
/// 바꾸는 것과 싸우지 않게.
mod hold {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect, NSString};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ptr::NonNull;
    use std::time::{Duration, Instant};

    /// 요청 뒤 되밀기를 되돌리는 시간 — 실측 되밀기는 요청 뒤 ~130ms 안에 왔다.
    const HOLD: Duration = Duration::from_millis(300);
    /// 이만큼(pt) 안의 차이는 반올림으로 본다.
    const SLACK: f64 = 0.5;

    struct Held {
        top_left: NSPoint,
        at: Instant,
        /// 이동·닫힘 알림 관찰 토큰 — 창이 닫히면 걷는다.
        observers: Vec<Retained<AnyObject>>,
    }

    thread_local! {
        /// 창(NSWindow 주소) → 앱이 마지막으로 요청한 왼쪽 위(AppKit 전역 좌표). 창이 닫히면 지운다 — 주소가
        /// 새 창에 다시 쓰여도 옛 자리로 끌려가지 않게.
        static HELD: RefCell<HashMap<usize, Held>> = RefCell::new(HashMap::new());
    }

    pub fn requested(window: &AnyObject, top_left: NSPoint) {
        let key = key(window);
        let known = HELD.with(|held| match held.borrow_mut().get_mut(&key) {
            Some(entry) => {
                entry.top_left = top_left;
                entry.at = Instant::now();
                true
            }
            None => false,
        });
        if !known {
            let observers = observe(window, key);
            HELD.with(|held| held.borrow_mut().insert(key, Held { top_left, at: Instant::now(), observers }));
        }
    }

    fn key(window: &AnyObject) -> usize {
        std::ptr::from_ref(window) as usize
    }

    fn observe(window: &AnyObject, key: usize) -> Vec<Retained<AnyObject>> {
        let center: *mut AnyObject = unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };
        let add = |name: &str, block: &block2::Block<dyn Fn(NonNull<AnyObject>)>| -> Option<Retained<AnyObject>> {
            let name = NSString::from_str(name);
            unsafe {
                msg_send![center, addObserverForName: &*name, object: window, queue: std::ptr::null_mut::<AnyObject>(), usingBlock: block]
            }
        };
        let moved = block2::RcBlock::new(move |note: NonNull<AnyObject>| on_moved(key, note));
        let closing = block2::RcBlock::new(move |_: NonNull<AnyObject>| forget(key));
        [add("NSWindowDidMoveNotification", &moved), add("NSWindowWillCloseNotification", &closing)]
            .into_iter()
            .flatten()
            .collect()
    }

    fn on_moved(key: usize, note: NonNull<AnyObject>) {
        let want = HELD.with(|held| {
            held.borrow().get(&key).filter(|entry| entry.at.elapsed() < HOLD).map(|entry| entry.top_left)
        });
        let Some(want) = want else {
            return;
        };
        let window: *mut AnyObject = unsafe { msg_send![note.as_ptr(), object] };
        if window.is_null() {
            return;
        }
        let frame: NSRect = unsafe { msg_send![window, frame] };
        let top_left = NSPoint::new(frame.origin.x, frame.origin.y + frame.size.height);
        if (top_left.x - want.x).abs() > SLACK || (top_left.y - want.y).abs() > SLACK {
            let _: () = unsafe { msg_send![window, setFrameTopLeftPoint: want] };
        }
    }

    fn forget(key: usize) {
        let Some(entry) = HELD.with(|held| held.borrow_mut().remove(&key)) else {
            return;
        };
        let center: *mut AnyObject = unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };
        for token in entry.observers {
            let _: () = unsafe { msg_send![center, removeObserver: &*token] };
        }
    }
}

pub fn set_cloaked(window: &Window, cloaked: bool) {
    let alpha: f64 = if cloaked { 0.0 } else { 1.0 };
    if let Some(ns_window) = ns_window(window) {
        let _: () = unsafe { msg_send![ns_window, setAlphaValue: alpha] };
    }
}

pub fn set_overlay(window: &Window) {
    if let Some(ns_window) = ns_window(window) {
        let _: () = unsafe { msg_send![ns_window, setIgnoresMouseEvents: Bool::YES] };
        let _: () = unsafe { msg_send![ns_window, setHasShadow: Bool::NO] };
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
