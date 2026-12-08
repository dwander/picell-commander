//! 아이콘만 있는 단추 — 타이틀바·도구줄 공용. 관례적인 아이콘 단추라 쉬는 동안 바탕 없이 둔다(규칙 13 예외).

use gpui::{
    Div, ElementId, Hsla, InteractiveElement as _, ParentElement as _, Stateful, Styled as _, div, px,
};
use gpui_component::{Icon, IconNamed, Sizable as _};

/// 단추 한 변 — 글자 단추([`super::label_button`])의 높이도 이 값이다.
pub const BUTTON_SIZE: f32 = 30.0;
/// 모서리 반지름 — 글자 단추도 같다.
pub const BUTTON_RADIUS: f32 = 6.0;

/// `hover` 는 마우스가 올라갔을 때 바탕 — 놓이는 면(틀·본문)에 따라 호출부가 고른다.
pub fn icon_button(id: impl Into<ElementId>, icon: impl IconNamed, hover: Hsla) -> Stateful<Div> {
    icon_button_with(id, Icon::new(icon).small(), hover)
}

/// 아이콘 크기를 호출부가 고르는 판 — 입력칸 안 작은 단추처럼 단추 크기도 다른 자리. 단추 크기·모서리는 `.size()`·`.rounded()`
/// 로 덮는다.
pub fn icon_button_with(id: impl Into<ElementId>, icon: Icon, hover: Hsla) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .size(px(BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(BUTTON_RADIUS))
        .hover(move |style| style.bg(hover))
        .child(icon)
}
