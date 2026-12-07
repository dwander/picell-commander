//! 명령 모음 — 작업대 맨 위. 왼쪽은 고른 항목에 하는 파일 작업, 오른쪽은 보기 방식과 오른쪽 패널 토글
//! (프로토타입: 작업·보기 방식 단추는 동작 없음).
//!
//! 위 도구줄([`crate::ui::toolbar`])이 "어디를 보나"(이동·경로·검색)라면 이 줄은 "무엇을 하나·어떻게 보나"다. 단추는 관례적인
//! 도구 아이콘이라 쉬는 동안 바탕 없이 두고(규칙 13 예외), 이름은 툴팁으로 보인다. 패널 토글은 열려 있는 동안 고름 덧칠로
//! 눌린 모습이다.

use super::Workbench;
use super::side_panel::SidePanel;
use crate::assets::AppIcon;
use crate::ui::divider::Divider;
use crate::ui::icon_button::icon_button;
use crate::ui::label_button::label_button;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Context, Div, ElementId, IntoElement, ParentElement as _, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use std::collections::BTreeSet;

/// 명령 모음 높이 — 단추(30)와 위아래 여백.
const COMMAND_BAR_H: f32 = 40.0;
/// 단추 묶음 사이 세로 구분선 높이.
const SEPARATOR_H: f32 = 16.0;

/// 파일 작업 단추 묶음 — (id, 아이콘, 이름). 묶음 사이에 구분선이 선다.
const ACTION_GROUPS: &[&[(&str, AppIcon, &str)]] = &[
    &[
        ("cut", AppIcon::Scissors, "잘라내기"),
        ("copy", AppIcon::Copy, "복사"),
        ("paste", AppIcon::ClipboardPaste, "붙여넣기"),
    ],
    &[
        ("rename", AppIcon::Pencil, "이름 바꾸기"),
        ("share", AppIcon::Share, "공유"),
        ("delete", AppIcon::Trash, "삭제"),
    ],
    &[("more", AppIcon::Ellipsis, "더 보기")],
];

/// 보기 방식 단추 — 패널 토글 앞에 선다 (프로토타입: 동작 없음).
const VIEW_MODES: &[(&str, AppIcon, &str)] = &[
    ("view-list", AppIcon::List, "목록 보기"),
    ("view-grid", AppIcon::LayoutGrid, "격자 보기"),
    ("view-dual", AppIcon::Columns, "두 판 보기"),
];

pub fn command_bar(panels: &BTreeSet<SidePanel>, cx: &Context<Workbench>) -> impl IntoElement {
    let new = label_button("new", AppIcon::Plus, "새로 만들기", cx)
        .child(Icon::new(AppIcon::ChevronDown).xsmall().text_color(cx.theme().muted_foreground));

    let actions = h_flex()
        .flex_1()
        .min_w_0()
        .gap_1()
        .items_center()
        .overflow_hidden()
        .child(new)
        .children(ACTION_GROUPS.iter().flat_map(|group| {
            std::iter::once(separator().into_any_element())
                .chain(group.iter().map(|&(id, icon, label)| tool(id, icon, label, cx).into_any_element()))
        }));

    let toggles = SidePanel::ALL.map(|panel| {
        let open = panels.contains(&panel);
        tool(panel.element_id("panel-toggle"), panel.icon(), panel.title(), cx)
            .when(open, |button| button.bg(cx.theme().list_active))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_panel(panel, cx)))
    });

    let view = h_flex()
        .flex_shrink_0()
        .gap_1()
        .items_center()
        .children(VIEW_MODES.iter().map(|&(id, icon, label)| tool(id, icon, label, cx)))
        .child(separator())
        .children(toggles);

    h_flex()
        .flex_shrink_0()
        .h(px(COMMAND_BAR_H))
        .px_1p5()
        .gap_3()
        .items_center()
        .child(actions)
        .child(view)
}

/// 도구 아이콘 단추 — 이름은 툴팁으로.
fn tool(id: impl Into<ElementId>, icon: AppIcon, label: &'static str, cx: &App) -> Stateful<Div> {
    icon_button(id, icon, cx.theme().list_hover)
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
}

/// 단추 묶음 사이 짧은 세로선.
fn separator() -> impl IntoElement {
    div().h(px(SEPARATOR_H)).mx_1().child(Divider::vertical().in_well())
}
