//! 앱 창 — 열기·닫기와 창 루트 뷰.

mod commander_window;
mod commands;
mod esc_hold;
mod placement;
pub mod window_memory;

pub use commander_window::CommanderWindow;
pub use placement::{Placement, fit};

use crate::platform;
use crate::tabs::{TabList, drag, hosts};
use crate::ui::chrome;
use crate::workspace::{WorkspaceId, WorkspaceStore};
use gpui::{
    App, AppContext as _, Bounds, Pixels, Size, Task, TitlebarOptions, Window, WindowBounds, WindowHandle,
    WindowOptions, point, px, size,
};
use gpui_component::Root;

pub const APP_NAME: &str = "PiCell Commander";
/// 창 최소 크기 — 탭 몇 장과 창 조절 단추가 들어갈 폭.
const MIN_W: f32 = 560.0;
const MIN_H: f32 = 360.0;
/// 첫 창에 열어 둘 탭 수.
const INITIAL_TABS: usize = 3;

/// 창 최소 크기(논리 px) — 창 옵션과 자리 맞추기([`placement`])가 같이 쓴다.
fn min_window_size() -> Size<Pixels> {
    size(px(MIN_W), px(MIN_H))
}

/// 창 명령·배치 기억을 준비하고 창 닫힘을 지켜본다 — 끌기가 그 창에서 시작됐으면 걷고, 마지막 탭 창이 닫히면
/// 앱을 끝낸다(고스트 창은 세지 않는다).
pub fn init(cx: &mut App) {
    commands::init(cx);
    window_memory::init(cx);
    cx.on_window_closed(|cx, id| {
        drag::window_closed(id, cx);
        window_memory::forget(id, cx);
        match hosts::unregister(id, cx) {
            Some(0) => cx.quit(),
            // 남은 창 중 맨 앞이 기억할 창이 된다.
            Some(_) => window_memory::record_front(cx),
            None => {}
        }
    })
    .detach();
}

/// 첫 창 — 목업 작업공간 몇 개를 탭으로, 지난번에 쓰던 자리([`window_memory`])에 연다. 못 열면 창 없이 남지 않게 끝낸다.
pub fn open_first_window(cx: &mut App) {
    let tabs = Vec::from_fn(INITIAL_TABS, |_| WorkspaceStore::create(cx));
    let placement = window_memory::restored(cx).or_else(|| Placement::initial(cx));
    open_window(placement, tabs, cx, |opened, cx| {
        if let Err(error) = opened {
            eprintln!("첫 창을 열지 못해 끝낸다: {error:#}");
            cx.quit();
        }
    });
}

/// [새 창] — 지금 창과 같은 크기로 한 칸 비켜 연다. 그대로 겹치면 아무 일도 안 일어난 것처럼 보인다.
/// 지금 창 자리를 못 재면(모니터를 못 읽음) 첫 창 자리에.
fn open_new_window(current: &Window, cx: &mut App) {
    let placement =
        window_memory::placement_of(current, cx).map(Placement::cascaded).or_else(|| Placement::initial(cx));
    let tab = WorkspaceStore::create(cx);
    open_window(placement, vec![tab], cx, move |opened, cx| {
        if let Err(error) = opened {
            eprintln!("새 창을 열지 못했다: {error:#}");
            WorkspaceStore::remove(tab, cx);
        }
    });
}

/// 창이 열린 뒤(못 열었으면 그 에러로) `opened` 를 부른다. GPUI 의 창 열기는 비동기다(gpui-fast v0.1.22 부터 —
/// 요청은 다음 틱에 처리된다). 기다리는 동안 요청(`task`)을 쥐고 있는다 — 떨어뜨리면 요청이 취소된다.
pub fn when_opened<V: 'static>(
    task: Task<anyhow::Result<WindowHandle<V>>>,
    cx: &mut App,
    opened: impl FnOnce(anyhow::Result<WindowHandle<V>>, &mut App) + 'static,
) {
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| opened(result, cx));
    })
    .detach();
}

/// 탭 창을 연다 — 창을 여는 유일한 길(관문). 첫 탭을 고른 채로 연다. 창은 다음 틱에 열리고([`when_opened`]),
/// 열렸는지는 `opened` 가 받는다 — 열리기 전에 그 창이 있다고 보고 움직이지 않는다.
/// `placement` 가 있으면 그 자리가 있는 모니터에 맞춰([`placement::fit`]) 연다. 없으면(모니터를 읽지 못함) 주 모니터 가운데.
pub fn open_window(
    placement: Option<Placement>,
    tabs: Vec<WorkspaceId>,
    cx: &mut App,
    opened: impl FnOnce(anyhow::Result<()>, &mut App) + 'static,
) {
    let (window_bounds, display_id, exact_origin) = match placement {
        None => (WindowBounds::Windowed(Bounds::centered(None, placement::fallback_size(cx), cx)), None, None),
        Some(placement) => {
            // 탭 창은 최소 크기 아래로 열지 않는다 — 기억한 배치는 바깥 입력이다.
            let placement = Placement { size: placement.size.max(&min_window_size()), ..placement };
            let fitted = placement::fit(placement, cx);
            if placement.maximized && !platform::OPENS_ELSEWHERE_THEN_MOVES {
                // 옮기면 최대화가 어그러진다 — 복원 자리는 `fit` 이 GPUI 좌표로 옮겨 넘긴 그대로다.
                (WindowBounds::Maximized(fitted.bounds), fitted.display, None)
            } else {
                // macOS 는 최대화로 열 모니터를 GPUI 에 알려 줄 수 없다 — 최대화로 열면 늘 주 모니터 가운데에 열리고 풀면
                // 거기로 돌아간다. 복원 자리에 창 모드로 열고 옮긴 뒤 확대한다(아래 `zoom_after_move`,
                // `platform::OPENS_ELSEWHERE_THEN_MOVES`).
                (WindowBounds::Windowed(fitted.bounds), fitted.display, Some(fitted.origin))
            }
        }
    };
    // 최대화를 창 모드로 열었으면(macOS) 옮긴 뒤 확대한다 — Windows 는 위에서 `Maximized` 로 열어 늘 false.
    let zoom_after_move = placement.is_some_and(|placement| placement.maximized) && exact_origin.is_some();
    // 자동화 인스턴스(가상 입력 시험)는 사용자가 쓰던 창 앞으로 튀어나와 포커스를 뺏지 않는다.
    let focus = !crate::dev_automation::enabled();
    // GPUI 가 다른 자리에 연 뒤 옮기는 창은 숨긴 채 열고, 자리를 잡은 뒤 보인다 — 안 그러면 연 자리에 한두 프레임 보인다.
    // 보이기는 활성화로 하므로 포커스를 뺏지 않는 자동화 인스턴스는 그대로 보이며 연다.
    let reveal_after_move = platform::OPENS_ELSEWHERE_THEN_MOVES && exact_origin.is_some() && focus;
    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        window_min_size: Some(min_window_size()),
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
    let task = cx.open_window(options, move |window, cx| {
        platform::install_edge_magnet(window);
        // GPUI 의 창 열기 자리는 Windows 에서 테두리만큼 어긋날 수 있다 — 첫 그림 전에 바로잡는다.
        if let Some(origin) = exact_origin {
            platform::move_window(window, origin, cx);
        }
        if zoom_after_move {
            // 옮기기 뒤에 예약된다 — 옮긴 화면에서 확대하고, 확대한 다음에 보인다.
            window
                .spawn(cx, async move |cx| {
                    let _ = cx.update(|window, _| {
                        platform::maximize_moved(window);
                        if reveal_after_move {
                            window.activate_window();
                        }
                    });
                })
                .detach();
        } else if reveal_after_move {
            // 옮기기와 같은 줄에 뒤따라 예약된다 — 자리를 잡은 다음에 보인다.
            window.activate_window();
        }
        let active = tabs.first().copied();
        let list = cx.new(|_| TabList::new(tabs, active));
        hosts::register(window.window_handle(), &list, cx);
        let view = cx.new(|cx| CommanderWindow::new(list, window, cx));
        cx.new(|cx| Root::new(view, window, cx))
    });
    when_opened(task, cx, |result, cx| opened(result.map(drop), cx));
}
