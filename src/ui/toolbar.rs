//! 도구줄 — 고른 탭 바로 아래, 탭과 같은 면. 이동 단추·경로·검색·보기 방식 (프로토타입: 동작 없음).
//!
//! 주소줄·검색칸은 테두리 없이 본문에서 한 단계 파인 면(`AppColors::field` — [`crate::theme`])으로만 읽힌다.

use super::icon_button::icon_button;
use crate::assets::AppIcon;
use crate::theme;
use crate::workspace::Workspace;
use gpui::{App, Div, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};

/// 도구줄 높이.
const TOOLBAR_H: f32 = 44.0;
/// 경로·검색 칸 높이와 모서리.
const FIELD_H: f32 = 30.0;
const FIELD_RADIUS: f32 = 8.0;
/// 검색 칸 폭.
const SEARCH_W: f32 = 220.0;
/// 성격이 다른 단추 묶음(이동 · 경로 · 보기 방식) 사이 빈칸.
const GROUP_GAP: f32 = 6.0;

pub fn toolbar(workspace: Option<&Workspace>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let hover = theme.list_hover;
    let location = workspace.map(|w| w.location.clone()).unwrap_or_default();
    let crumbs = location.split(['\\', '/']).filter(|s| !s.is_empty()).map(SharedString::from).collect::<Vec<_>>();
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
        .h(px(TOOLBAR_H))
        .px_2()
        .gap_1()
        .items_center()
        .bg(theme.background)
        .border_b_1()
        .border_color(theme.border)
        .child(icon_button("nav-back", AppIcon::ArrowLeft, hover))
        .child(icon_button("nav-forward", AppIcon::ArrowRight, hover))
        .child(icon_button("nav-up", AppIcon::ArrowUp, hover))
        .child(icon_button("nav-refresh", AppIcon::Refresh, hover))
        .child(div().w(px(GROUP_GAP)))
        .child(path)
        .child(search)
        .child(div().w(px(GROUP_GAP)))
        .child(icon_button("view-list", AppIcon::List, hover))
        .child(icon_button("view-grid", AppIcon::LayoutGrid, hover))
        .child(icon_button("view-dual", AppIcon::Columns, hover))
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
