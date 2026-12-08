//! 창을 넘나드는 탭 끌기.
//!
//! GPUI 의 끌어 놓기(`on_drag`/`on_drop`)는 한 창 안에서만 돈다 — 누른 창이 마우스를 붙잡아(Windows
//! `SetCapture`, macOS 는 누른 창이 끌기 이벤트를 계속 받는다) 다른 창에는 이벤트가 가지 않기 때문이다.
//! 그래서 탭 끌기는 이 모듈이 직접 판정한다:
//!
//! 1. 누른 창의 탭줄이 창 단위 마우스 리스너로 이동·놓기를 받아 [`handle_mouse_move`]·[`handle_mouse_up`] 을 부른다.
//! 2. 커서를 **화면 공간**([`crate::platform`])으로 옮겨, 모든 창([`super::hosts`])의 탭줄 띠를 위 창부터 맞춰 본다 —
//!    탭줄 자리는 창 폭·전체화면 여부만으로 계산되므로([`StripGeometry`]) 그 창을 그리지 않고도 안다.
//! 3. 결과([`Over`])를 [`TabDrag`] 에 적고 알리면 각 창의 탭줄이 그것을 보고 미리보기를 그린다. **탭 목록
//!    자체는 놓을 때([`commit`])까지 바뀌지 않는다** — 그래서 Esc 로 언제든 되돌릴 수 있다.
//!
//! 끌기 방식은 둘이다.
//! - **탭 끌기**([`Mode::Tab`]) — 탭이 둘 이상인 창. 탭줄 밖으로 나가면 고스트([`super::ghost`])가 커서에
//!   붙고, 빈 곳에 놓으면 그 탭을 든 새 창이 열린다.
//! - **창 끌기**([`Mode::Window`]) — 탭이 하나뿐인 창. 창이 통째로 커서를 따라오다가 다른 창 탭줄에 닿으면
//!   창은 감춰지고(클로킹) 그 탭줄에 탭으로 끼어든다. 거기 놓으면 탭이 합쳐지고 빈 창은 닫힌다.
//!
//! 끌기는 원래 창이 닫히면([`window_closed`]) 걷히고, 원래 창이 활성을 잃으면(다른 앱으로 전환 — OS 가 마우스
//! 캡처를 풀어 이벤트가 끊긴다) 취소된다(창 루트가 [`cancel`] 을 부른다).

use super::layout::{StripGeometry, TAB_TOP};
use super::{TabList, ghost, hosts};
use crate::app::Placement;
use crate::platform;
use crate::workspace::{WorkspaceId, WorkspaceStore};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Entity, Global, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Size, Window, WindowId, point, px,
};

/// 누른 뒤 이만큼(논리 px) 움직여야 끌기가 시작된다 — 그 전에 떼면 그냥 누름(탭 고르기)이다.
const DRAG_THRESHOLD: f32 = 5.0;

/// 끌기 상태 — 앱에 하나. 탭줄들이 이 엔티티를 관찰해 미리보기를 그린다.
#[derive(Default)]
pub struct TabDrag {
    press: Option<Press>,
    session: Option<Session>,
}

struct DragGlobal(Entity<TabDrag>);

impl Global for DragGlobal {}

/// 끌기 상태 엔티티를 만든다. 첫 창보다 먼저.
pub fn init(cx: &mut App) {
    let entity = cx.new(|_| TabDrag::default());
    cx.set_global(DragGlobal(entity));
}

/// 끌기 상태 엔티티.
pub fn entity(cx: &App) -> Entity<TabDrag> {
    cx.global::<DragGlobal>().0.clone()
}

/// 눌렀지만 아직 끌기 문턱을 넘지 않은 탭.
#[derive(Clone, Copy)]
struct Press {
    window: WindowId,
    tab: WorkspaceId,
    /// 누른 자리(화면 공간).
    down: Point<Pixels>,
    /// 누른 자리 − 탭 몸통 왼쪽 위 (누른 창의 논리 px).
    grab: Point<Pixels>,
    tab_width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Tab,
    /// `offset` = 커서 − 창 내용 왼쪽 위, `start` = 끌기 전 창 내용 왼쪽 위(Esc 로 되돌릴 자리). 둘 다 화면 공간.
    Window { offset: Point<Pixels>, start: Point<Pixels> },
}

/// 끄는 탭이 어느 탭줄 어디에 끼어 있는가.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insert {
    /// 들어갈 칸(0 ..= 다른 탭 수).
    pub slot: usize,
    /// 끄는 탭 몸통 왼쪽 끝(줄 좌표) — 커서를 따라간다.
    pub left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Strip { window: WindowId, insert: Insert },
    Detached,
}

/// 고스트 창 상태.
#[derive(Clone, Copy)]
enum Ghost {
    NotOpened,
    /// 여는 중 — 창 열기는 다음 틱에 처리된다. 열리면 [`ghost_opened`] 가 붙인다.
    Opening,
    Open { handle: AnyWindowHandle, shown: bool },
    /// 만들지 못했다 — 이번 끌기에서는 다시 시도하지 않는다(실패를 마우스 이동마다 되풀이하지 않게).
    Failed,
}

struct Session {
    tab: WorkspaceId,
    source: WindowId,
    grab: Point<Pixels>,
    tab_width: f32,
    mode: Mode,
    over: Over,
    ghost: Ghost,
    source_cloaked: bool,
}

/// 한 창의 탭줄이 그릴 때 보는 끌기 상태.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    pub tab: WorkspaceId,
    /// 끄는 탭이 이 창 목록에서 들려 나가 있다 — 남은 탭들이 빈자리를 메운다.
    pub lifted: bool,
    /// 끄는 탭이 이 탭줄에 끼어 있다.
    pub insert: Option<Insert>,
}

impl TabDrag {
    /// `window` 의 탭줄이 그릴 미리보기. 이 창과 상관없는 끌기면 `None`.
    pub fn preview(&self, window: WindowId) -> Option<Preview> {
        let session = self.session.as_ref()?;
        let lifted = session.source == window && session.mode == Mode::Tab;
        let insert = match session.over {
            Over::Strip { window: target, insert } if target == window => Some(insert),
            _ => None,
        };
        (lifted || insert.is_some()).then_some(Preview { tab: session.tab, lifted, insert })
    }

    /// 탭을 끌고 있는가.
    pub fn is_dragging(&self) -> bool {
        self.session.is_some()
    }
}

/// 고른 탭으로 **보일** 탭 — 탭줄과 본문이 함께 쓴다. 끄는 탭이 이 창 탭줄에 끼어 있으면 그 탭(크롬처럼
/// 그 창이 끄는 탭의 내용을 미리 보인다), 고른 탭이 들려 나갔으면 그 자리 이웃, 아니면 고른 탭 그대로.
pub fn shown_active(
    tabs: &[WorkspaceId],
    active: Option<WorkspaceId>,
    preview: Option<Preview>,
) -> Option<WorkspaceId> {
    let Some(preview) = preview else {
        return active;
    };
    if preview.insert.is_some() {
        return Some(preview.tab);
    }
    if preview.lifted && active == Some(preview.tab) {
        let index = tabs.iter().position(|t| *t == preview.tab).unwrap_or(0);
        let others: Vec<WorkspaceId> = tabs.iter().copied().filter(|t| *t != preview.tab).collect();
        return TabList::neighbor(&others, index);
    }
    active
}

/// 누른 탭과 끌기를 시작한 창.
fn current(cx: &App) -> (Option<Press>, Option<WindowId>) {
    let state = entity(cx).read(cx);
    (state.press, state.session.as_ref().map(|s| s.source))
}

/// 누름·끌기를 걷어 낸다 — 끌기 중이었으면 그 끌기를 돌려준다(고스트는 이미 닫았다 — 여는 중이었으면
/// 열린 뒤 [`ghost_opened`] 가 닫는다).
fn take(cx: &mut App) -> Option<Session> {
    let session = entity(cx).update(cx, |state, _| {
        state.press = None;
        state.session.take()
    })?;
    if let Ghost::Open { handle, .. } = session.ghost {
        ghost::close(handle, cx);
    }
    Some(session)
}

/// 미리보기가 바뀌었다고 탭줄들에 알린다.
fn notify(cx: &mut App) {
    entity(cx).update(cx, |_, cx| cx.notify());
}

fn clear_press(cx: &mut App) {
    entity(cx).update(cx, |state, _| state.press = None);
}

/// 탭을 눌렀다 — 끌기 후보로 기억한다. `body_origin` 은 그 탭 몸통의 왼쪽 위(창 좌표).
pub fn press(
    tab: WorkspaceId,
    position: Point<Pixels>,
    body_origin: Point<Pixels>,
    tab_width: f32,
    window: &Window,
    cx: &mut App,
) {
    let press = Press {
        window: window.window_handle().window_id(),
        tab,
        down: platform::pointer_screen(window, position),
        grab: position - body_origin,
        tab_width,
    };
    entity(cx).update(cx, |state, _| state.press = Some(press));
}

/// 창 단위 마우스 이동 — 누른 창의 탭줄이 받아 넘긴다(커서가 창 밖이어도 온다).
pub fn handle_mouse_move(event: &MouseMoveEvent, window: &mut Window, cx: &mut App) {
    let me = window.window_handle().window_id();
    let (press, source) = current(cx);
    let cursor = platform::pointer_screen(window, event.position);
    if event.pressed_button != Some(MouseButton::Left) {
        // 자동화 인스턴스에는 사용자의 진짜 마우스 이동(단추 안 눌림)이 가상 끌기 사이에 끼어든다 — 끌리는 창이 진짜
        // 커서 밑으로 옮겨질 때도 OS 가 그런 이동을 보낸다. 거기서는 뗌이 늘 명시적으로 오므로 이것으로 끝내지 않는다.
        if crate::dev_automation::enabled() {
            return;
        }
        // 단추를 뗀 이벤트를 놓쳤다 — 보이는 자리에 놓는다.
        if source == Some(me) {
            finish(cursor, window, cx);
        } else if press.is_some_and(|p| p.window == me) {
            clear_press(cx);
        }
        return;
    }
    match source {
        Some(source) if source != me => return,
        Some(_) => {}
        None => {
            let Some(press) = press.filter(|p| p.window == me) else {
                return;
            };
            let moved = (cursor - press.down) / platform::screen_scale(window);
            if moved.x.as_f32().hypot(moved.y.as_f32()) < DRAG_THRESHOLD {
                return;
            }
            start(press, window, cx);
        }
    }
    update(cursor, window, cx);
}

/// 창 단위 마우스 놓기. 끌기를 끝냈으면 `true` — 다른 요소가 이 놓기를 클릭으로 받지 않게 한다.
pub fn handle_mouse_up(event: &MouseUpEvent, window: &mut Window, cx: &mut App) -> bool {
    if event.button != MouseButton::Left {
        return false;
    }
    let me = window.window_handle().window_id();
    let (press, source) = current(cx);
    if source == Some(me) {
        finish(platform::pointer_screen(window, event.position), window, cx);
        return true;
    }
    if press.is_some_and(|p| p.window == me) {
        clear_press(cx);
    }
    false
}

/// 이 창에서 시작한 끌기를 취소한다(Esc, 창이 활성을 잃음) — 탭 목록은 놓을 때까지 바뀌지 않으므로
/// 미리보기만 걷는다. 취소했으면 `true`.
pub fn cancel(window: &mut Window, cx: &mut App) -> bool {
    let me = window.window_handle().window_id();
    let (press, source) = current(cx);
    if source != Some(me) {
        if press.is_some_and(|p| p.window == me) {
            clear_press(cx);
        }
        return false;
    }
    let Some(session) = take(cx) else {
        return false;
    };
    if let Mode::Window { start, .. } = session.mode {
        platform::move_window(window, start, cx);
    }
    if session.source_cloaked {
        platform::set_cloaked(window, false);
    }
    notify(cx);
    true
}

/// 창이 닫혔다 — 그 창에서 시작한 끌기·누름을 걷는다. 안 걷으면 끌기가 끝나지 않은 채로 남아 다른 창에서
/// 탭 끌기가 막히고, 고스트와 다른 창의 미리보기 탭이 그대로 남는다.
pub fn window_closed(id: WindowId, cx: &mut App) {
    let (press, source) = current(cx);
    if source == Some(id) {
        take(cx);
        notify(cx);
    } else if press.is_some_and(|p| p.window == id) {
        clear_press(cx);
    }
}

/// 문턱을 넘었다 — 끌기를 시작한다.
fn start(press: Press, window: &Window, cx: &mut App) {
    let source = hosts::tabs_of(press.window, cx);
    let count = source.as_ref().map_or(0, |t| t.read(cx).len());
    let slot = source.and_then(|t| t.read(cx).index_of(press.tab)).unwrap_or(0);
    // 탭 하나뿐인 창은 창째 끈다. 최대화된 창은 창을 끌 수 없으니 탭 끌기로 — 빈 곳에 놓으면 새 창이
    // 그 자리에 열리고 빈 원래 창은 닫힌다.
    let origin = platform::to_screen(window, Point::default());
    let mode = if count <= 1 && !window.is_maximized() && !window.is_fullscreen() {
        Mode::Window { offset: press.down - origin, start: origin }
    } else {
        Mode::Tab
    };
    let over = match mode {
        Mode::Tab => Over::Strip { window: press.window, insert: Insert { slot, left: 0.0 } },
        Mode::Window { .. } => Over::Detached,
    };
    let session = Session {
        tab: press.tab,
        source: press.window,
        grab: press.grab,
        tab_width: press.tab_width,
        mode,
        over,
        ghost: Ghost::NotOpened,
        source_cloaked: false,
    };
    entity(cx).update(cx, |state, _| {
        state.press = None;
        state.session = Some(session);
    });
}

/// 커서가 움직였다 — 어느 탭줄 위인지 다시 판정하고 화면(고스트·창 위치)을 맞춘다.
fn update(cursor: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let drag = entity(cx);
    let Some(mut session) = drag.update(cx, |state, _| state.session.take()) else {
        return;
    };
    let strips = strip_hits(&session, window, cx);
    session.over = retarget(session.over, session.grab.x.as_f32(), session.tab_width, &strips, cursor);
    present(&mut session, cursor, window, cx);
    drag.update(cx, |state, cx| {
        state.session = Some(session);
        cx.notify();
    });
}

/// 탭줄을 가진 창 하나의 판정 재료 — 위치·크기는 화면 공간.
#[derive(Clone, Copy, Debug)]
struct StripHit {
    window: WindowId,
    origin: Point<Pixels>,
    size: Size<Pixels>,
    /// 그 창의 논리 px → 화면 공간 배율.
    scale: f32,
    geometry: StripGeometry,
    /// 그 탭줄의 탭 수(끄는 탭 제외).
    others: usize,
}

impl StripHit {
    /// 커서(화면 공간) → 이 창의 내용 좌표(논리 px).
    fn local(&self, cursor: Point<Pixels>) -> (f32, f32) {
        let p = (cursor - self.origin) / self.scale;
        (p.x.as_f32(), p.y.as_f32())
    }

    fn contains(&self, cursor: Point<Pixels>) -> bool {
        let p = cursor - self.origin;
        let (x, y) = (p.x.as_f32(), p.y.as_f32());
        x >= 0.0 && y >= 0.0 && x < self.size.width.as_f32() && y < self.size.height.as_f32()
    }
}

/// 모든 창의 탭줄 판정 재료 — 위 창부터. 창 끌기 중에는 끌려 다니는 창 자신을, 그리고 화면에 안 보이는
/// 창(최소화·다른 가상 데스크톱)을 뺀다.
fn strip_hits(session: &Session, current: &Window, cx: &mut App) -> Vec<StripHit> {
    let me = current.window_handle().window_id();
    let mut hits = Vec::new();
    for host in hosts::front_to_back(cx) {
        let id = host.handle.window_id();
        if id == session.source && matches!(session.mode, Mode::Window { .. }) {
            continue;
        }
        let Some(tabs) = host.tabs.upgrade() else {
            continue;
        };
        let mut others = tabs.read(cx).len();
        if id == session.source {
            others = others.saturating_sub(1);
        }
        let measure = |window: &Window| {
            let scale = platform::screen_scale(window);
            let viewport = window.viewport_size();
            let origin = platform::to_screen(window, Point::default());
            (platform::is_on_screen(window), origin, viewport, scale, super::strip_geometry(window))
        };
        // 지금 이벤트를 받는 창은 이미 빌려 쓰는 중이라 핸들로 다시 열 수 없다 — 받은 `Window` 로 읽는다.
        let frame = if id == me {
            Some(measure(current))
        } else {
            host.handle.update(cx, |_, window, _| measure(window)).ok()
        };
        let Some((on_screen, origin, viewport, scale, geometry)) = frame else {
            continue;
        };
        if !on_screen {
            continue;
        }
        hits.push(StripHit {
            window: id,
            origin,
            size: gpui::size(viewport.width * scale, viewport.height * scale),
            scale,
            geometry,
            others,
        });
    }
    hits
}

/// 커서(화면 공간) 아래 탭줄을 고른다. `grab_x`·`tab_width` 는 누른 창에서 잰 잡은 자리·탭 폭(논리 px).
///
/// 이미 붙어 있는 탭줄은 넓은 띠([`StripGeometry::detach_band_contains`])를 벗어날 때까지 놓지 않는다 —
/// 경계에서 붙었다 떨어졌다를 되풀이하지 않게. 새로 붙을 탭줄은 위 창부터 보고, 커서가 어떤 창의 몸통에
/// 가려져 있으면 그 아래 창 탭줄은 보지 않는다.
fn retarget(over: Over, grab_x: f32, tab_width: f32, strips: &[StripHit], cursor: Point<Pixels>) -> Over {
    let kept = match over {
        Over::Strip { window, .. } => strips.iter().find(|hit| {
            let (x, y) = hit.local(cursor);
            hit.window == window && hit.geometry.detach_band_contains(x, y)
        }),
        Over::Detached => None,
    };
    let target = kept.or_else(|| {
        for hit in strips {
            let (x, y) = hit.local(cursor);
            if hit.geometry.attach_band_contains(x, y) {
                return Some(hit);
            }
            if hit.contains(cursor) {
                return None;
            }
        }
        None
    });
    let Some(hit) = target else {
        return Over::Detached;
    };
    let (x, _) = hit.local(cursor);
    let target_width = hit.geometry.tab_width(hit.others + 1);
    // 탭 폭이 다른 탭줄로 가면 잡은 자리를 폭에 비례해 옮긴다 — 커서가 탭의 같은 부분을 문다.
    let target_grab = grab_x * (target_width / tab_width);
    let left = StripGeometry::clamp_drag_left(x - hit.geometry.left - target_grab, target_width, hit.others);
    let slot = StripGeometry::insertion_slot(left, target_width, hit.others);
    Over::Strip { window: hit.window, insert: Insert { slot, left } }
}

/// 판정 결과대로 화면을 맞춘다 — 고스트를 보이고 옮기거나, 창 끌기면 창을 옮기거나 감춘다.
fn present(session: &mut Session, cursor: Point<Pixels>, window: &mut Window, cx: &mut App) {
    match (session.mode, session.over) {
        (Mode::Tab, Over::Strip { .. }) => {
            if let Ghost::Open { handle, shown: true } = session.ghost {
                ghost::set_shown(handle, false, cx);
                session.ghost = Ghost::Open { handle, shown: false };
            }
        }
        (Mode::Tab, Over::Detached) => match session.ghost {
            Ghost::Open { handle, shown } => {
                ghost::move_to(handle, cursor, session.grab, cx);
                if !shown {
                    ghost::set_shown(handle, true, cx);
                    session.ghost = Ghost::Open { handle, shown: true };
                }
            }
            Ghost::NotOpened => {
                let title = WorkspaceStore::title(session.tab, cx);
                ghost::open(title, session.tab_width, cursor, session.grab, cx, ghost_opened);
                session.ghost = Ghost::Opening;
            }
            Ghost::Opening | Ghost::Failed => {}
        },
        (Mode::Window { .. }, Over::Strip { .. }) => {
            if !session.source_cloaked {
                platform::set_cloaked(window, true);
                session.source_cloaked = true;
            }
        }
        (Mode::Window { offset, .. }, Over::Detached) => {
            if session.source_cloaked {
                platform::set_cloaked(window, false);
                session.source_cloaked = false;
            }
            // 타이틀바로 끌 때(OS 가 옮긴다)처럼 화면 끝 근처에서 달라붙는다.
            let origin = platform::magnetize(window, cursor - offset);
            platform::move_window(window, origin, cx);
        }
    }
}

/// 고스트 창이 열렸다(못 열었으면 `None`) — 기다리던 끌기에 붙인다. 그 사이 끌기가 끝났으면(놓기·취소) 바로 닫고,
/// 커서가 탭줄 위로 돌아가 있으면 감춘다(그 탭줄이 탭을 그린다). 자리는 다음 이동부터 [`present`] 가 맞춘다.
fn ghost_opened(handle: Option<AnyWindowHandle>, cx: &mut App) {
    let drag = entity(cx);
    let waiting = drag.read(cx).session.as_ref().filter(|s| matches!(s.ghost, Ghost::Opening)).map(|s| s.over);
    let Some(over) = waiting else {
        if let Some(handle) = handle {
            ghost::close(handle, cx);
        }
        return;
    };
    let ghost = match handle {
        Some(handle) => {
            let shown = over == Over::Detached;
            if !shown {
                ghost::set_shown(handle, false, cx);
            }
            Ghost::Open { handle, shown }
        }
        None => Ghost::Failed,
    };
    // 탭줄이 그리는 미리보기는 그대로라 알리지 않는다.
    drag.update(cx, |state, _| {
        if let Some(session) = &mut state.session {
            session.ghost = ghost;
        }
    });
}

/// 놓았다 — 미리보기대로 탭 목록을 바꾸고 고스트를 걷는다.
fn finish(cursor: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let Some(session) = take(cx) else {
        return;
    };
    let source_closed = commit(&session, cursor, window, cx);
    if session.source_cloaked && !source_closed {
        platform::set_cloaked(window, false);
    }
    notify(cx);
}

/// 탭 목록에 놓기를 반영한다. 원래 창이 그 자리에서 비어 닫혔으면 `true` — 떼어 낸 탭은 새 창이 열린 뒤(다음 틱)
/// 원래 창에서 빠지므로 여기서는 `false`.
fn commit(session: &Session, cursor: Point<Pixels>, window: &mut Window, cx: &mut App) -> bool {
    let Some(source) = hosts::tabs_of(session.source, cx) else {
        return false;
    };
    match session.over {
        Over::Strip { window: target, insert } if target == session.source => {
            source.update(cx, |list, cx| {
                list.move_to(session.tab, insert.slot);
                list.activate(session.tab);
                cx.notify();
            });
            false
        }
        Over::Strip { window: target, insert } => {
            let Some(target_tabs) = hosts::tabs_of(target, cx) else {
                return false;
            };
            target_tabs.update(cx, |list, cx| {
                list.insert(insert.slot, session.tab);
                cx.notify();
            });
            if let Some(handle) = hosts::handle_of(target, cx) {
                let _ = handle.update(cx, |_, target_window, _| target_window.activate_window());
            }
            super::remove_tab(&source, session.tab, window, cx)
        }
        Over::Detached => match session.mode {
            // 창이 이미 놓은 자리에 와 있다.
            Mode::Window { .. } => false,
            Mode::Tab => {
                // 새 창은 원래 창의 (최대화 전) 크기로, 탭이 놓은 자리에서 커서를 물도록 연다.
                let size = window.window_bounds().get_bounds().size;
                let geometry = StripGeometry::for_window(size.width.as_f32(), false);
                let body = point(px(geometry.left), px(TAB_TOP));
                let scale = platform::display_scale_at(cursor);
                let origin = cursor - (session.grab + body) * scale;
                let placement = Placement { origin, size, anchor: cursor, maximized: false };
                let (tab, source_window) = (session.tab, window.window_handle());
                crate::app::open_window(Some(placement), vec![tab], cx, move |opened, cx| match opened {
                    // 이벤트 밖이라 원래 창은 핸들로 연다 — 그 사이 닫혔으면 뺄 것도 없다.
                    Ok(()) => {
                        let _ = source_window.update(cx, |_, window, cx| super::remove_tab(&source, tab, window, cx));
                    }
                    // 새 창을 못 열었으면 탭은 원래 창에 그대로 둔다 — 탭이 사라지지 않게.
                    Err(error) => eprintln!("떼어 낸 탭의 창을 열지 못했다: {error:#}"),
                });
                false
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::chrome::TITLE_BAR_H;
    use gpui::size;

    fn id(raw: u64) -> WorkspaceId {
        WorkspaceId::for_test(raw)
    }

    fn window(raw: u64) -> WindowId {
        WindowId::from(raw)
    }

    fn hit(raw: u64, origin: (f32, f32), scale: f32, others: usize) -> StripHit {
        let (w, h) = (1000.0, 700.0);
        StripHit {
            window: window(raw),
            origin: point(px(origin.0), px(origin.1)),
            size: size(px(w * scale), px(h * scale)),
            scale,
            geometry: StripGeometry::for_window(w, false),
            others,
        }
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    #[test]
    fn shown_active_follows_preview() {
        let tabs = [id(0), id(1), id(2)];
        let none = shown_active(&tabs, Some(id(1)), None);
        assert_eq!(none, Some(id(1)));
        // 다른 창에서 끌어 온 탭이 끼어 있으면 그 탭.
        let insert = Preview { tab: id(9), lifted: false, insert: Some(Insert { slot: 0, left: 0.0 }) };
        assert_eq!(shown_active(&tabs, Some(id(1)), Some(insert)), Some(id(9)));
        // 고른 탭이 들려 나가면 같은 자리 이웃.
        let lifted = Preview { tab: id(1), lifted: true, insert: None };
        assert_eq!(shown_active(&tabs, Some(id(1)), Some(lifted)), Some(id(2)));
        // 고르지 않은 탭이 들려 나가면 고른 탭 그대로.
        assert_eq!(shown_active(&tabs, Some(id(0)), Some(lifted)), Some(id(0)));
    }

    #[test]
    fn retarget_keeps_strip_until_detach_band_is_left() {
        let strips = [hit(1, (0.0, 0.0), 1.0, 3)];
        let below = at(400.0, TITLE_BAR_H + 20.0);
        let attached = Over::Strip { window: window(1), insert: Insert { slot: 0, left: 0.0 } };
        std::assert_matches!(retarget(attached, 10.0, 100.0, &strips, below), Over::Strip { .. });
        // 떨어져 있던 탭은 같은 자리에서 붙지 않는다.
        assert_eq!(retarget(Over::Detached, 10.0, 100.0, &strips, below), Over::Detached);
        let far = at(400.0, TITLE_BAR_H + 200.0);
        assert_eq!(retarget(attached, 10.0, 100.0, &strips, far), Over::Detached);
    }

    #[test]
    fn retarget_ignores_strips_hidden_under_a_front_window() {
        // 앞 창(1)의 몸통이 뒤 창(2)의 탭줄을 덮고 있다.
        let strips = [hit(1, (0.0, 0.0), 1.0, 2), hit(2, (0.0, 300.0), 1.0, 2)];
        let over_back_strip = at(400.0, 310.0);
        assert_eq!(retarget(Over::Detached, 10.0, 100.0, &strips, over_back_strip), Over::Detached);
    }

    #[test]
    fn retarget_measures_each_window_in_its_own_scale() {
        // 배율 2 모니터의 창 — 화면 공간 좌표를 그 창의 논리 px 로 나눠 잰다.
        let strips = [hit(1, (2000.0, 0.0), 2.0, 2)];
        let left = strips[0].geometry.left;
        let cursor = at(2000.0 + 2.0 * (left + 30.0), 2.0 * 20.0);
        match retarget(Over::Detached, 10.0, 100.0, &strips, cursor) {
            Over::Strip { window: w, insert } => {
                assert_eq!(w, window(1));
                assert_eq!(insert.slot, 0);
            }
            Over::Detached => panic!("배율 2 창의 탭줄에 붙어야 한다"),
        }
    }
}
