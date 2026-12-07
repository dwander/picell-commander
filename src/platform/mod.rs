//! OS 별 창 조작 façade (규칙 12) — 호출부는 cfg 를 모른다.
//!
//! ## 화면 공간
//! 창을 넘나드는 탭 끌기는 여러 창의 위치를 **한 좌표계**에서 견줘야 한다. GPUI 의 창 좌표(`Window::bounds`)는 그 좌표계가
//! 아니다 — Windows 는 "물리 px ÷ 그 창의 배율"(배율이 다른 모니터의 창끼리 못 견준다), macOS 는 **창이 있는 화면 기준**
//! (모니터가 둘이면 화면마다 원점이 다르다, 맥 세션 실측). 그래서 앱 안에서 화면 위치는 **화면 공간**으로 다룬다:
//! - Windows: 물리 px (가상 화면 원점 기준).
//! - macOS: 포인트, 주 화면 왼쪽 위가 원점이고 y 가 아래로 커진다 — AppKit 의 전역 좌표(왼쪽 아래 원점, y 위로)를
//!   주 화면 높이로 뒤집은 것. GPUI 를 거치지 않고 NSWindow·NSScreen 에서 직접 읽는다.

mod magnet;
pub mod volumes;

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
#[cfg_attr(not(debug_assertions), expect(dead_code, reason = "자동화 채널(디버그 빌드 전용)만 쓴다"))]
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

/// 모니터 전체 사각형 — 화면 공간. 창 자리를 "그 모니터의 어디" 로 기억할 때 기준이 된다([`crate::app::window_memory`]).
/// GPUI 의 모니터 좌표는 macOS 에서 원점이 모두 (0,0) 이라 쓰지 못한다.
pub fn display_frame(id: DisplayId) -> Option<Bounds<Pixels>> {
    imp::display_frame(id)
}

/// GPUI 에 창을 열 자리로 넘길 원점 — 화면 공간 `origin` 을 배율 `scale` 인 모니터의 GPUI 좌표로.
///
/// Windows 의 GPUI 는 창 자리를 **작업 공간 좌표**(주 모니터 작업 영역 왼쪽 위가 (0,0))로 읽고 쓴다 — 작업 표시줄이 위·왼쪽에
/// 있으면 화면 공간과 그 두께만큼 어긋난다. 또 GPUI 는 창 원점을 실제 내용보다 아래 테두리 절반(100% 에서 4px) 아래로 셈한다.
/// 연 뒤 옮기는 창은 [`move_window`] 가 바로잡지만, 최대화로 여는 창은 옮길 수 없어 복원 자리(풀면 돌아갈 자리)가 처음부터
/// 맞아야 한다 — 창 모드에서 잰 자리(전체화면 전 모습)를 최대화의 복원 자리로 넘기면 그만큼 위로 돌아왔다.
pub fn gpui_window_origin(origin: Point<Pixels>, scale: f32) -> Point<Pixels> {
    imp::gpui_window_origin(origin, scale)
}

/// GPUI 가 알려 준 복원 자리(`WindowBounds` 의 원점 — 최대화·전체화면을 풀면 돌아갈 내용 왼쪽 위)를 화면 공간으로.
/// `display` 는 창이 있는 모니터 틀([`display_frame`]) — macOS 의 GPUI 창 좌표는 그 모니터 왼쪽 위가 원점이다.
/// [`gpui_window_origin`] 의 반대 — 창 모드에서 잰 내용 자리와 같은 기준이 된다.
pub fn restore_on_screen(window: &Window, restore: Point<Pixels>, display: Bounds<Pixels>) -> Point<Pixels> {
    imp::restore_on_screen(window, restore, display)
}

/// 화면 공간 점에 창을 열 때 GPUI 에 알려 줄 모니터. 없으면 GPUI 기본(주 모니터)에 연 뒤 [`move_window`] 로 옮긴다.
///
/// Windows 는 배율이 다른 모니터로 옮기면 창이 그 비율만큼 커지므로(GPUI `fast::initial_placement`) 처음부터 그 모니터에 연다.
/// macOS 는 포인트 크기가 모니터를 옮겨도 그대로라 옮기기로 충분하다 — GPUI 의 맥 모니터 좌표는 원점이 모두 (0,0) 이라 고를 수도 없다.
pub fn gpui_display_at(point: Point<Pixels>, cx: &App) -> Option<DisplayId> {
    imp::gpui_display_at(point, cx)
}

/// 놓은 자리에 여는 창을 GPUI 가 다른 자리(주 모니터 가운데)에 연 뒤 [`move_window`] 로 옮기는가 — macOS
/// ([`gpui_display_at`] 이 모니터를 고르지 못한다). 그러면 연 자리에 창이 한두 프레임 보였다가 옮겨지므로
/// [`crate::app::open_window`] 가 숨긴 채 열고 옮긴 뒤 보인다. Windows 는 처음부터 그 모니터의 그 자리 근처에 연다.
/// 최대화도 같다 — 최대화로 열면 주 모니터에 열리므로 복원 자리에 창 모드로 열고 옮긴 뒤 [`maximize_moved`] 로 확대한다.
pub const OPENS_ELSEWHERE_THEN_MOVES: bool = cfg_select! { target_os = "macos" => true, _ => false };

/// [`move_window`] 로 막 옮긴 창을 최대화한다(macOS 확대) — 이미 화면을 채웠으면 그대로 둔다(확대는 토글이다).
///
/// macOS 는 옮긴 직후 AppKit 되밀기를 붙잡는 동안([`move_window`]) 창이 움직이면 요청한 자리로 되돌리므로, 그 붙잡기를 먼저
/// 푼다 — 안 그러면 확대한 창이 옮긴 자리로 끌려가 화면 밖으로 삐져나간다.
pub fn maximize_moved(window: &mut Window) {
    imp::release_move_hold(window);
    if !window.is_maximized() {
        window.zoom_window();
    }
}

/// 창 내용의 왼쪽 위를 화면 공간 `origin` 에 둔다(크기는 그대로).
///
/// GPUI 의 `set_bounds` 는 Windows 에서 위 테두리만큼(4px) 어긋나고 macOS 에서는 화면 기준이라, 창을 직접 옮긴다.
/// 옮기기는 지금 이벤트 처리가 끝난 뒤에 한다 — 창을 옮기면 OS 가 그 창의 이동 알림을 곧바로 보내는데, 지금 그 창을
/// 빌려 쓰는 중이라 GPUI 가 받지 못한다(GPUI 의 `set_bounds` 도 같은 이유로 미룬다).
pub fn move_window(window: &mut Window, origin: Point<Pixels>, cx: &App) {
    imp::move_window(window, origin, cx);
}

/// **OS 가** 창을 옮기는 동안 가장자리 자석([`magnet`])을 건다 — 창마다 한 번, 창을 열 때.
///
/// - Windows: 타이틀바 끌기는 OS 의 이동 루프가 돌려 GPUI 를 거치지 않는다. 창 프로시저를 서브클래싱해, 루프가 매 이동마다
///   보내는 `WM_MOVING` 의 제안 사각형을 고쳐 돌려준다. 제안 사각형은 OS 가 매번 커서 위치에서 새로 계산하므로(고친 값이
///   쌓이지 않는다) 붙은 창도 커서를 더 끌면 자연스럽게 떨어진다.
/// - macOS: 할 일이 없다 — 창 서버가 끄는 도중에 화면 끝·Dock 윗변에서 창을 붙든다(picell-gpui 에서 실측, 사용자 결정).
pub fn install_edge_magnet(window: &Window) {
    imp::install_edge_magnet(window);
}

/// **앱이** 창을 옮길 때([`move_window`]) 내용 왼쪽 위 `origin`(화면 공간)을 가장자리 자석([`magnet`])에 맞춘 자리.
///
/// 탭 하나뿐인 창을 탭으로 끄는 것은 앱이 직접 옮기는 길이라 OS 의 이동 루프(Windows `WM_MOVING`)도, 창 서버의 붙들기(macOS)도
/// 타지 않는다 — 같은 창을 타이틀바로 끌면 붙고 탭으로 끌면 안 붙는 일이 없게 여기서 맞춘다.
pub fn magnetize(window: &Window, origin: Point<Pixels>) -> Point<Pixels> {
    imp::magnetize(window, origin)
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

/// 그림만 보여 주는 창으로 만든다 — 커서 바로 밑을 따라다니는 고스트.
///
/// - 마우스 입력을 받지 않고 아래로 흘려보낸다. Windows 는 누른 창이 마우스를 캡처해 고스트로 가는 입력이 없으니
///   할 일이 없다. macOS 는 커서 밑의 고스트 패널이 뗌을 가로챌 수 있다.
/// - OS 창 그림자를 끈다(그림자는 앱이 그린다). macOS 는 테두리 없는 투명 패널에도 그림자를 그리는데, 내용의 알파
///   (탭 + 반투명 그림자)를 따라 그려 탭 아래에 들쭉날쭉한 검은 띠가 생겼다(맥 세션 실측).
pub fn set_overlay(window: &Window) {
    imp::set_overlay(window);
}

/// 창이 지금 화면에 보이는가 — 최소화됐거나 다른 가상 데스크톱(Windows 는 셸이 클로킹한다, macOS 는 다른
/// Space)에 있으면 아니다. 사용자가 볼 수 없는 창의 탭줄에 탭을 넣지 않으려고 쓴다.
pub fn is_on_screen(window: &Window) -> bool {
    imp::is_on_screen(window)
}

#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
#[path = "other.rs"]
mod imp;
