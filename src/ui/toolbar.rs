//! 도구줄 — 고른 탭 바로 아래, 탭과 같은 면. 이동 단추·경로·검색 (프로토타입: 동작 없음). 보기 방식은 작업대의 명령 모음에
//! 있다([`super::workbench`]) — 이 줄은 "어디를 보나" 만 맡는다.
//!
//! 주소줄·검색칸은 테두리 없이 본문에서 한 단계 파인 면(`AppColors::field` — [`crate::theme`])으로만 읽힌다.
//!
//! 주소줄은 초점 판의 위치다. 판 상태(작업공간의 판 엔티티 — [`crate::workspace::Panes`])를 render 에서 읽는 작은 뷰라,
//! 판을 누를 때 창 전체가 아니라 이 줄만 다시 그려진다.

use super::icon_button::icon_button;
use crate::assets::AppIcon;
use crate::theme;
use crate::workspace::Panes;
use gpui::{
    App, Context, Div, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};

/// 경로·검색 칸 높이와 모서리 — 도구줄 높이는 이 칸·단추 높이 그대로다(둘레 여백은 감싸는 쪽이 준다 — [`super::GUTTER`]).
const FIELD_H: f32 = 30.0;
const FIELD_RADIUS: f32 = 8.0;
/// 검색 칸 폭.
const SEARCH_W: f32 = 220.0;
/// 이동 단추 묶음과 경로 사이 빈칸.
const GROUP_GAP: f32 = 6.0;

pub struct Toolbar {
    /// 보여 줄 작업공간의 두 판 — [`crate::app::CommanderWindow`] 이 알려 준다(작업대와 같은 것).
    panes: Option<Entity<Panes>>,
}

impl Toolbar {
    pub fn new(panes: Option<Entity<Panes>>) -> Self {
        Self { panes }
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
        toolbar(location.unwrap_or_default(), cx)
    }
}

fn toolbar(location: SharedString, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let hover = theme.list_hover;
    let mut crumbs = location.split(['\\', '/']).filter(|s| !s.is_empty()).map(SharedString::from).collect::<Vec<_>>();
    // 조각이 없는 맥 루트(`/`)는 위치 그대로 한 조각.
    if crumbs.is_empty() && !location.is_empty() {
        crumbs.push(location.clone());
    }
    let last = crumbs.len().saturating_sub(1);

    let path = field(cx)
        .flex_1()
        .min_w_0()
        .gap_1()
        .overflow_hidden()
        .child(Icon::new(AppIcon::HardDrive).small().text_color(theme.muted_foreground))
        .children(crumbs.into_iter().enumerate().flat_map(move |(i, crumb)| {
            let color = if i == last { theme.foreground } else { theme.muted_foreground };
            [
                Icon::new(AppIcon::ChevronRight).xsmall().text_color(theme.muted_foreground).into_any_element(),
                div().flex_shrink_0().text_color(color).child(crumb).into_any_element(),
            ]
        }));

    let search = field(cx)
        .w(px(SEARCH_W))
        .flex_shrink_0()
        .gap_2()
        .text_color(theme.muted_foreground)
        .child(Icon::new(AppIcon::Search).small())
        .child("이 폴더에서 검색");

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
        .child(search)
}

/// 입력칸 바탕 — 주소줄·검색칸이 같이 쓴다. 폭·간격·내용은 호출부가 정한다.
fn field(cx: &App) -> Div {
    h_flex()
        .h(px(FIELD_H))
        .px_3()
        .items_center()
        .rounded(px(FIELD_RADIUS))
        .bg(theme::app_colors(cx).field)
        .text_sm()
}
