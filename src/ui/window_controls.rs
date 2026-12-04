//! Windows 창 조절 단추(최소화·최대화/복원·닫기).
//!
//! 클릭은 우리가 처리하지 않는다 — `window_control_area` 로 자리만 알리면 GPUI 의 비클라이언트 판정
//! (`WM_NCHITTEST` → `HTMINBUTTON` 등)으로 OS 가 직접 처리한다. 그래서 Windows 11 의 스냅 레이아웃
//! (최대화 단추에 마우스를 올리면 뜨는 배치 고르기)도 그대로 뜬다. macOS 는 신호등이라 그리지 않는다.
//!
//! 전체화면만 예외다 — GPUI 가 비클라이언트 판정을 건너뛰고 캡션 스타일을 걷어, 자리만 알린 단추는 호버만 되고 눌러도
//! 아무 일이 없다. 그때는 앱이 클릭을 처리한다(picell-gpui 가 쓰는 Kit `TitleBar` 의 포크 패치와 같은 동작).

use super::chrome::WINDOW_CONTROL_W;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, WindowControlArea, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};

pub fn window_controls(window: &Window, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (hover, hover_fg) = (theme.tab, theme.foreground);
    let fullscreen = window.is_fullscreen();
    let max_icon =
        if fullscreen || window.is_maximized() { IconName::WindowRestore } else { IconName::WindowMaximize };
    let control = |id, icon, area, hover, hover_fg| control(id, icon, area, hover, hover_fg, fullscreen);
    h_flex()
        .h_full()
        .text_color(theme.tab_foreground)
        .child(control("window-minimize", IconName::WindowMinimize, WindowControlArea::Min, hover, hover_fg))
        .child(control("window-maximize", max_icon, WindowControlArea::Max, hover, hover_fg))
        .child(control(
            "window-close",
            IconName::WindowClose,
            WindowControlArea::Close,
            theme.danger,
            theme.danger_foreground,
        ))
}

fn control(
    id: &'static str,
    icon: IconName,
    area: WindowControlArea,
    hover: Hsla,
    hover_fg: Hsla,
    fullscreen: bool,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(WINDOW_CONTROL_W))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        // 뒤에 깔린 타이틀바 끌기 자리보다 이 단추 자리가 먼저 잡히게.
        .occlude()
        .hover(move |style| style.bg(hover).text_color(hover_fg))
        .when(!fullscreen, |button| button.window_control_area(area))
        .when(fullscreen, |button| {
            button.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(move |_, window, _| {
                match area {
                    WindowControlArea::Min => window.minimize_window(),
                    // 가운데 단추는 "되돌리기" — 최대화로 바꾸면 전체화면 자리와 다툰다.
                    WindowControlArea::Max => window.toggle_fullscreen(),
                    WindowControlArea::Close => window.remove_window(),
                    _ => {}
                }
            })
        })
        .child(Icon::new(icon).small())
}
