//! Windows 창 조절 단추(최소화·최대화/복원·닫기).
//!
//! 클릭은 우리가 처리하지 않는다 — `window_control_area` 로 자리만 알리면 GPUI 의 비클라이언트 판정
//! (`WM_NCHITTEST` → `HTMINBUTTON` 등)으로 OS 가 직접 처리한다. 그래서 Windows 11 의 스냅 레이아웃
//! (최대화 단추에 마우스를 올리면 뜨는 배치 고르기)도 그대로 뜬다. macOS 는 신호등이라 그리지 않는다.

use super::chrome::WINDOW_CONTROL_W;
use gpui::{
    App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window,
    WindowControlArea, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};

pub fn window_controls(window: &Window, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (hover, hover_fg) = (theme.tab, theme.foreground);
    let max_icon = if window.is_maximized() { IconName::WindowRestore } else { IconName::WindowMaximize };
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
        .window_control_area(area)
        .child(Icon::new(icon).small())
}
