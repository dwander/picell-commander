//! 아이콘과 글자가 있는 단추 — 사이드바의 설정, 작업대 명령 모음의 새로 만들기. 쉬는 동안에도 테두리로 단추임이 보인다(규칙 13).

use super::icon_button::{BUTTON_RADIUS, BUTTON_SIZE};
use gpui::{
    App, Div, ElementId, InteractiveElement as _, ParentElement as _, SharedString, Stateful, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconNamed, Sizable as _};

/// 폭·뒤에 붙는 아이콘 같은 나머지는 호출부가 정한다.
pub fn label_button(
    id: impl Into<ElementId>,
    icon: impl IconNamed,
    label: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let hover = theme.list_hover;
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .h(px(BUTTON_SIZE))
        .px_2()
        .gap_2()
        .items_center()
        .rounded(px(BUTTON_RADIUS))
        .border_1()
        .border_color(theme.input)
        .text_sm()
        .hover(move |style| style.bg(hover))
        .child(Icon::new(icon).small().text_color(theme.muted_foreground))
        .child(label.into())
}
