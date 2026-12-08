//! 도구줄 — 고른 탭 바로 아래, 탭과 같은 면. 이동 단추·주소줄·검색 막대 (프로토타입: 이동 단추는 동작 없음). 보기 방식은
//! 작업대의 명령 모음에 있다([`super::workbench`]) — 이 줄은 "어디를 보나" 만 맡는다.
//!
//! `[← → ↑ ⟳]  ( 💽 › 경로 … 지금 폴더          ⌄ | ⌘ ) (🔍)`
//!
//! 주소줄·검색 막대는 테두리 없이 본문에서 한 단계 파인 면(`AppColors::field` — [`crate::theme`])으로만 읽힌다. 주소줄 오른쪽
//! 끝은 폴더 기록 펼침 단추와 명령 팔레트 단추 — 구분선이 둘을 가른다(펼침 단추는 경로에 딸린 것, 명령 팔레트는 따로 선
//! 동작). 둘은 자리만 잡아 두었다 — 구현은 `docs/todo.md`. 검색 막대는 쉬는 동안 돋보기 하나만 보이다가 누르면 주소줄을
//! 밀며 넓어진다([`search_bar`]).
//!
//! 주소줄은 초점 판의 위치다. 판 상태(작업공간의 판 엔티티 — [`crate::workspace::Panes`])를 render 에서 읽는 작은 뷰라,
//! 판을 누를 때 창 전체가 아니라 이 줄만 다시 그려진다.

mod search_bar;

use super::divider::Divider;
use super::icon_button::{icon_button, icon_button_with};
use crate::assets::AppIcon;
use crate::theme;
use crate::workspace::Panes;
use gpui::{
    App, AppContext as _, Context, Div, ElementId, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    Render, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use search_bar::SearchBar;

/// 주소줄·검색 막대 높이와 모서리 — 도구줄 높이는 이 칸·단추 높이 그대로다(둘레 여백은 감싸는 쪽이 준다 — [`super::GUTTER`]).
const FIELD_H: f32 = 30.0;
const FIELD_RADIUS: f32 = 8.0;
/// 칸 안쪽 여백 — 칸 안 단추가 칸 가장자리에 붙지 않고, 위아래가 같아 칸 높이를 고르게 채운다.
const FIELD_PAD: f32 = 3.0;
/// 칸 안 단추(폴더 기록·명령 팔레트·돋보기·검색 닫기) 한 변 — 칸 안쪽을 위아래로 꽉 채운다.
const FIELD_ITEM: f32 = FIELD_H - 2.0 * FIELD_PAD;
/// 칸 안 단추의 모서리 — 칸 모서리와 같은 중심의 호(칸 반지름 − 안쪽 여백)라 단추 호버 면과 칸 사이 틈이 고르다.
const FIELD_ITEM_RADIUS: f32 = FIELD_RADIUS - FIELD_PAD;
/// 폴더 기록 단추와 명령 팔레트 단추 사이 세로 구분선 높이.
const FIELD_SEP_H: f32 = 14.0;
/// 이동 단추 묶음과 경로 사이 빈칸.
const GROUP_GAP: f32 = 6.0;

pub struct Toolbar {
    /// 보여 줄 작업공간의 두 판 — [`crate::app::CommanderWindow`] 이 알려 준다(작업대와 같은 것).
    panes: Option<Entity<Panes>>,
    /// 검색 막대 — 창마다 하나. 넓어지는 애니메이션이 이 막대만 다시 그리도록 따로 선 뷰다.
    search: Entity<SearchBar>,
}

impl Toolbar {
    pub fn new(panes: Option<Entity<Panes>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self { panes, search: cx.new(|cx| SearchBar::new(window, cx)) }
    }

    /// 보여 줄 작업공간이 바뀌었다.
    pub fn show(&mut self, panes: Option<Entity<Panes>>, cx: &mut Context<Self>) {
        if panes != self.panes {
            self.panes = panes;
            cx.notify();
        }
    }
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let location = self.panes.as_ref().map(|panes| panes.read(cx).focused_pane().location.clone());
        toolbar(location.unwrap_or_default(), &self.search, cx)
    }
}

fn toolbar(location: SharedString, search: &Entity<SearchBar>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let hover = theme.list_hover;
    let mut crumbs = location.split(['\\', '/']).filter(|s| !s.is_empty()).map(SharedString::from).collect::<Vec<_>>();
    // 조각이 없는 맥 루트(`/`)는 위치 그대로 한 조각.
    if crumbs.is_empty() && !location.is_empty() {
        crumbs.push(location.clone());
    }
    let last = crumbs.len().saturating_sub(1);

    // 경로 자취 — 남는 폭을 다 받고, 넘치면 오른쪽 끝 단추 앞에서 자른다.
    let trail = h_flex()
        .flex_1()
        .min_w_0()
        .mr_1()
        .gap_1()
        .items_center()
        .overflow_hidden()
        .child(Icon::new(AppIcon::HardDrive).small().text_color(theme.muted_foreground))
        .children(crumbs.into_iter().enumerate().flat_map(move |(i, crumb)| {
            let color = if i == last { theme.foreground } else { theme.muted_foreground };
            [
                Icon::new(AppIcon::ChevronRight).xsmall().text_color(theme.muted_foreground).into_any_element(),
                div().flex_shrink_0().text_color(color).child(crumb).into_any_element(),
            ]
        }));

    // 오른쪽 끝 — 폴더 기록 펼침 단추 | 명령 팔레트 단추. 자리만 잡아 두었다(누르면 아무것도 안 한다 — `docs/todo.md`).
    let path = field(cx)
        .flex_1()
        .min_w_0()
        .pl_3()
        .child(trail)
        .child(field_button("folder-history", Icon::new(AppIcon::ChevronDown).xsmall(), "폴더 기록", cx))
        .child(div().flex_shrink_0().h(px(FIELD_SEP_H)).mx_0p5().child(Divider::vertical().in_field()))
        .child(field_button("command-palette", Icon::new(AppIcon::Command).xsmall(), "명령 팔레트", cx));

    h_flex()
        .flex_shrink_0()
        .gap_1()
        .items_center()
        .child(icon_button("nav-back", AppIcon::ArrowLeft, hover))
        .child(icon_button("nav-forward", AppIcon::ArrowRight, hover))
        .child(icon_button("nav-up", AppIcon::ArrowUp, hover))
        .child(icon_button("nav-refresh", AppIcon::Refresh, hover))
        .child(div().w(px(GROUP_GAP)))
        .child(path)
        .child(search.clone())
}

/// 입력칸 바탕 — 주소줄·검색 막대가 같이 쓴다. 안쪽 여백은 칸 안 단추에 맞춘 [`FIELD_PAD`] — 글자로 시작하는 칸은 왼쪽을
/// 덮는다. 폭·내용은 호출부가 정한다.
fn field(cx: &App) -> Div {
    h_flex()
        .h(px(FIELD_H))
        .p(px(FIELD_PAD))
        .items_center()
        .rounded(px(FIELD_RADIUS))
        .bg(theme::app_colors(cx).field)
        .text_sm()
}

/// 칸 안 아이콘 단추 — 칸 모서리와 같은 중심으로 둥글린 작은 단추, 이름은 툴팁으로. 누름을 삼킨다 — 창 루트가 누름으로
/// 포커스를 가져가면 펼친 검색칸이 먼저 흐려져(비었으면 접힘) 막대가 접혔다 펴지며 튄다.
fn field_button(id: impl Into<ElementId>, icon: Icon, label: &'static str, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    icon_button_with(id, icon, theme.list_hover)
        .size(px(FIELD_ITEM))
        .rounded(px(FIELD_ITEM_RADIUS))
        .text_color(theme.muted_foreground)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
}
