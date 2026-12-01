//! 커스텀 타이틀바 — 왼쪽 사이드바 토글, 가운데 작업공간 탭줄, (Windows) 오른쪽 창 조절 단추.
//!
//! 모든 자리는 [`super::chrome`] 치수로 절대 배치한다 — 탭줄 자리가 창 폭만으로 정해져야 다른 창에서 끄는
//! 탭이 이 창 탭줄을 맞출 수 있다([`crate::tabs::drag`]).
//!
//! 창 끌기: 맨 아래 깔린 끌기 층이 `WindowControlArea::Drag` 를 맡는다. Windows 는 이 자리를 OS 가
//! 제목 표시줄로 다뤄(이동·두 번 눌러 최대화·우클릭 시스템 메뉴) 우리가 할 일이 없다. macOS 는 창이
//! 타이틀바 끌기를 앱에 맡기므로(`app_owns_titlebar_drag`) 누른 뒤 움직이면 `start_window_move` 를 부른다.
//! 탭·단추는 `occlude` 로 이 층을 가린다.

use super::chrome::{APP_STARTS_WINDOW_MOVE, DRAWS_WINDOW_CONTROLS, LEADING_INSET, SIDEBAR_TOGGLE_SLOT_W, TITLE_BAR_H};
use super::icon_button::icon_button;
use super::window_controls::window_controls;
use crate::assets::AppIcon;
use crate::tabs::TabStrip;
use crate::tabs::layout::StripGeometry;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Entity, InteractiveElement as _, IntoElement, MouseButton, MouseMoveEvent,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, WindowControlArea, div,
    px,
};
use gpui_component::ActiveTheme as _;
use std::cell::Cell;
use std::rc::Rc;

/// 이벤트 처리기끼리만 주고받는 "끌기 층을 눌렀다" 표시(macOS 창 끌기) — 그리는 쪽은 읽지 않는다.
pub type TitleDragArmed = Rc<Cell<bool>>;

pub fn title_bar(
    strip: &Entity<TabStrip>,
    on_toggle_sidebar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    drag_armed: &TitleDragArmed,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let geometry = StripGeometry::for_width(window.viewport_size().width.as_f32());

    div()
        .id("title-bar")
        .relative()
        .flex_shrink_0()
        .w_full()
        .h(px(TITLE_BAR_H))
        .bg(theme.title_bar)
        .text_color(theme.tab_foreground)
        .child(drag_layer(drag_armed.clone()))
        // 틀과 도구줄 사이 선 — 탭줄보다 먼저 칠해 고른 탭이 덮어 끊는다.
        .child(div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(theme.title_bar_border))
        .child(
            div()
                .absolute()
                .left(px(LEADING_INSET))
                .top_0()
                .w(px(SIDEBAR_TOGGLE_SLOT_W))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    icon_button("sidebar-toggle", AppIcon::PanelLeft, theme.tab)
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(on_toggle_sidebar),
                ),
        )
        .child(
            div()
                .absolute()
                .left(px(geometry.left))
                .top_0()
                .w(px(geometry.width()))
                .h_full()
                .child(strip.clone()),
        )
        .when(DRAWS_WINDOW_CONTROLS, |bar| {
            bar.child(div().absolute().right_0().top_0().h_full().child(window_controls(window, cx)))
        })
}

/// 맨 아래 깔린 창 끌기 층.
fn drag_layer(armed: TitleDragArmed) -> impl IntoElement {
    let (on_down, on_move, on_up, on_up_out) = (armed.clone(), armed.clone(), armed.clone(), armed);
    div()
        .id("title-drag")
        .absolute()
        .size_full()
        .window_control_area(WindowControlArea::Drag)
        .when(APP_STARTS_WINDOW_MOVE, |layer| {
            layer
                .on_mouse_down(MouseButton::Left, move |event, window, _| {
                    if event.click_count >= 2 {
                        window.titlebar_double_click();
                        on_down.set(false);
                    } else {
                        on_down.set(true);
                    }
                })
                .on_mouse_move(move |event: &MouseMoveEvent, window, _| {
                    if event.pressed_button == Some(MouseButton::Left) && on_move.replace(false) {
                        window.start_window_move();
                    }
                })
                .on_mouse_up(MouseButton::Left, move |_, _, _| on_up.set(false))
                // 이 층에서 눌렀다가 탭·단추 위나 창 밖에서 떼도 풀어야 한다 — 안 그러면 나중의 아무 끌기(탭 끌기
                // 도중 이 층을 지나는 것까지)가 창 이동을 시작한다.
                .on_mouse_up_out(MouseButton::Left, move |_, _, _| on_up_out.set(false))
        })
}
