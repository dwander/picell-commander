//! 앱 창 — 열기·닫기와 창 루트 뷰.

mod commander_window;
mod placement;

pub use commander_window::CommanderWindow;
pub use placement::{Placement, fit};

use crate::platform;
use crate::tabs::{TabList, drag, hosts};
use crate::ui::chrome;
use crate::workspace::{WorkspaceId, WorkspaceStore};
use gpui::{
    App, AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};
use gpui_component::Root;

const APP_NAME: &str = "PiCell Commander";
/// 첫 창 크기.
const DEFAULT_W: f32 = 1180.0;
const DEFAULT_H: f32 = 760.0;
/// 창 최소 크기 — 탭 몇 장과 창 조절 단추가 들어갈 폭.
const MIN_W: f32 = 560.0;
const MIN_H: f32 = 360.0;
/// 첫 창에 열어 둘 탭 수.
const INITIAL_TABS: usize = 3;

/// 창 닫힘을 지켜본다 — 끌기가 그 창에서 시작됐으면 걷고, 마지막 탭 창이 닫히면 앱을 끝낸다
/// (고스트 창은 세지 않는다).
pub fn init(cx: &mut App) {
    cx.on_window_closed(|cx, id| {
        drag::window_closed(id, cx);
        if hosts::unregister(id, cx) == Some(0) {
            cx.quit();
        }
    })
    .detach();
}

/// 첫 창 — 목업 작업공간 몇 개를 탭으로 연다. 못 열면 창 없이 남지 않게 끝낸다.
pub fn open_first_window(cx: &mut App) {
    let tabs = Vec::from_fn(INITIAL_TABS, |_| WorkspaceStore::create(cx));
    if let Err(error) = open_window(None, tabs, cx) {
        eprintln!("첫 창을 열지 못해 끝낸다: {error:#}");
        cx.quit();
    }
}

/// 탭 창을 연다 — 창을 여는 유일한 길(관문). 첫 탭을 고른 채로 연다.
/// `placement` 가 없으면 주 모니터 가운데, 있으면 그 자리가 있는 모니터에 맞춰([`placement::fit`]) 연다.
pub fn open_window(placement: Option<Placement>, tabs: Vec<WorkspaceId>, cx: &mut App) -> anyhow::Result<()> {
    let (bounds, display_id, exact_origin) = match placement {
        None => (Bounds::centered(None, size(px(DEFAULT_W), px(DEFAULT_H)), cx), None, None),
        Some(placement) => {
            let fitted = placement::fit(placement, cx);
            (fitted.bounds, fitted.display, Some(fitted.origin))
        }
    };
    // 자동화 인스턴스(가상 입력 시험)는 사용자가 쓰던 창 앞으로 튀어나와 포커스를 뺏지 않는다.
    let focus = !crate::dev_automation::enabled();
    // GPUI 가 다른 자리에 연 뒤 옮기는 창은 숨긴 채 열고, 자리를 잡은 뒤 보인다 — 안 그러면 연 자리에 한두 프레임 보인다.
    // 보이기는 활성화로 하므로 포커스를 뺏지 않는 자동화 인스턴스는 그대로 보이며 연다.
    let reveal_after_move = platform::OPENS_ELSEWHERE_THEN_MOVES && exact_origin.is_some() && focus;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id,
        window_min_size: Some(size(px(MIN_W), px(MIN_H))),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_NAME.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(chrome::TRAFFIC_LIGHT_X), px(chrome::TRAFFIC_LIGHT_Y))),
        }),
        // 타이틀바 끌기를 앱이 맡는다(macOS) — 안 그러면 AppKit 이 탭 누름까지 창 끌기로 가져간다.
        app_owns_titlebar_drag: true,
        focus,
        show: !reveal_after_move,
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        // GPUI 의 창 열기 자리는 Windows 에서 작업 영역 기준이라 작업 표시줄·테두리만큼 어긋난다 — 첫 그림 전에 바로잡는다.
        if let Some(origin) = exact_origin {
            platform::move_window(window, origin, cx);
        }
        if reveal_after_move {
            // 옮기기와 같은 줄에 뒤따라 예약된다 — 자리를 잡은 다음에 보인다.
            window.activate_window();
        }
        let active = tabs.first().copied();
        let list = cx.new(|_| TabList::new(tabs, active));
        hosts::register(window.window_handle(), &list, cx);
        let view = cx.new(|cx| CommanderWindow::new(list, window, cx));
        cx.new(|cx| Root::new(view, window, cx))
    })?;
    Ok(())
}
