//! 크기 조절 손잡이 — 두 칸 사이 경계에 서는 보이지 않는 띠. 마우스를 올리면(끄는 동안에도) 가는 선이 보이고 커서가 좌우
//! 화살표가 된다. 사이드바 가장자리·두 판 사이·오른쪽 패널 왼쪽 가장자리가 같은 손잡이를 쓴다. 계산은 [`super::resize`].
//!
//! ## 끌기는 GPUI `on_drag` 를 쓰지 않는다
//! GPUI 는 끄는 동안 마우스가 움직일 때마다 `window.refresh()` 로 창 전체를 다시 빌드한다(gpui-fast — 끌기 미리보기가 커서를
//! 따라오게 하려는 것). 그래서 손잡이를 누르면 그 뷰가 "끄는 중" 으로 적고, 끄는 동안만 창 단위 마우스 리스너
//! ([`drag_listeners`])를 단다 — 탭줄과 같은 길이라 마우스 캡처로 창 밖 이동·뗌도 온다. 바뀐 폭은 그 뷰만 다시 그린다.
//!
//! 끄는 동안은 창 전체를 덮는 보이지 않는 가림막을 맨 위에 깐다 — 커서가 손잡이를 벗어나도(가운데 멈춤 자리·폭 한도) 아래 행이
//! 호버로 칠해지지 않고, 커서는 창 어디서나 좌우 화살표다.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Bounds, DispatchPhase, Div, ElementId, InteractiveElement as _, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, SharedString, Stateful, Styled as _, Window, canvas, deferred, div, px,
};
use gpui_component::ActiveTheme as _;
use std::rc::Rc;

/// 손잡이 띠 폭 — 경계선(1px)보다 넓게 잡혀야 한다. 사이드바 손잡이는 본문 여백([`super::GUTTER`])을 채운다.
pub const SASH_W: f32 = 8.0;
/// 마우스를 올렸을 때·끄는 동안 보이는 선 두께.
const LINE_W: f32 = 2.0;
/// 그 선 — 흐린 글자색을 이만큼 옅게.
const LINE_OPACITY: f32 = 0.5;
/// 가림막이 놓인 자리에서 사방으로 뻗는 거리 — 어디에 놓여도 창 전체를 덮을 만큼(창 밖은 잘린다).
const SHIELD_REACH: f32 = 100_000.0;

/// 손잡이 모습.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SashLook {
    /// 쉬는 중 — 마우스를 올렸을 때만 선이 보인다.
    Idle,
    /// 끄는 중 — 커서가 손잡이를 벗어나도 선이 남는다.
    Dragging,
    /// 끄는 중이고 멈춤 자리(두 판이 같은 폭)에 붙었다 — 선이 강조색(작은 선 지시자 — 규칙 17)이다.
    Snapped,
}

/// 손잡이 하나 — 위아래로 부모를 채우는 절대 위치 띠. 가로 자리(`left`)와 누름(`on_mouse_down`)은 부르는 쪽이 단다.
/// 뒤의 요소(판 행 등)가 호버·누름을 받지 않게 가린다(`occlude`).
pub fn sash(id: impl Into<SharedString>, look: SashLook, cx: &App) -> Stateful<Div> {
    let id: SharedString = id.into();
    let theme = cx.theme();
    let color = match look {
        SashLook::Snapped => theme.primary,
        SashLook::Idle | SashLook::Dragging => theme.muted_foreground.opacity(LINE_OPACITY),
    };
    let line = div()
        .w(px(LINE_W))
        .h_full()
        .rounded_full()
        .bg(color)
        .when(look == SashLook::Idle, |line| line.opacity(0.0).group_hover(id.clone(), |style| style.opacity(1.0)));
    div()
        .id(ElementId::Name(id.clone()))
        .group(id)
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(SASH_W))
        .flex()
        .justify_center()
        .cursor_col_resize()
        .occlude()
        .child(line)
}

/// 끄는 동안만 그리는 창 단위 마우스 리스너와 가림막. 부모를 채우는 캔버스라 `on_move` 가 부모 사각형을 함께 받는다(판
/// 사이처럼 비율로 적는 폭은 그 폭이 있어야 한다). 왼쪽 단추를 떼거나, 떼진 채 움직이면(놓친 뗌) `on_end`.
///
/// 가림막은 `deferred` 라 맨 나중에(모든 뷰 위에) 그려지고, 놓인 자리에서 사방으로 [`SHIELD_REACH`] 만큼 뻗어 창 전체를 덮는다 —
/// 끄는 동안에만 붙는다(늘 붙어 있는 `deferred` 는 gpui-fast 가 루트를 지난 프레임에서 복사하지 못하게 한다). 창 단위 리스너는
/// 가림막과 상관없이 모든 이동·뗌을 받는다.
pub fn drag_listeners(
    on_move: impl Fn(Pixels, Bounds<Pixels>, &mut Window, &mut App) + 'static,
    on_end: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_end = Rc::new(on_end);
    let listeners = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let end_on_move = on_end.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                if event.pressed_button == Some(MouseButton::Left) {
                    on_move(event.position.x, bounds, window, cx);
                } else {
                    end_on_move(window, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    on_end(window, cx);
                }
            });
        },
    )
    .absolute()
    .size_full();
    let reach = px(-SHIELD_REACH);
    let shield =
        div().id("resize-shield").absolute().top(reach).left(reach).right(reach).bottom(reach).cursor_col_resize().occlude();
    div().absolute().size_full().child(listeners).child(deferred(shield))
}
