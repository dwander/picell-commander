//! 사이드바 — 즐겨찾기·드라이브 목업 목록 (프로토타입: 동작 없음). 타이틀바 왼쪽 토글로 접는다.
//!
//! 아래 끝에 바닥글 — 설정 단추(목업: 동작 없음)와 테마 토글([`super::theme_switch`]).

use super::theme_switch::theme_switch;
use crate::assets::AppIcon;
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

/// 사이드바 폭.
pub const SIDEBAR_W: f32 = 220.0;
/// 항목 높이·모서리.
const ITEM_H: f32 = 28.0;
const ITEM_RADIUS: f32 = 6.0;
/// 바닥글 단추 높이 — 테마 토글 높이와 맞춘다.
const FOOTER_BUTTON_H: f32 = 30.0;

const FAVORITES: &[(AppIcon, &str)] = &[
    (AppIcon::House, "홈"),
    (AppIcon::Monitor, "바탕 화면"),
    (AppIcon::Download, "다운로드"),
    (AppIcon::FileText, "문서"),
    (AppIcon::Image, "사진"),
    (AppIcon::Music, "음악"),
    (AppIcon::Clock, "최근 항목"),
];

const DRIVES: &[(AppIcon, &str)] = &[
    (AppIcon::HardDrive, "로컬 디스크 (C:)"),
    (AppIcon::HardDrive, "작업 (D:)"),
    (AppIcon::HardDrive, "백업 (E:)"),
];

pub fn sidebar(cx: &App) -> impl IntoElement {
    v_flex()
        .w(px(SIDEBAR_W))
        .h_full()
        .flex_shrink_0()
        .bg(cx.theme().sidebar)
        .border_r_1()
        .border_color(cx.theme().sidebar_border)
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .p_2()
                .gap_4()
                .child(section("favorites", "즐겨찾기", FAVORITES, cx))
                .child(section("drives", "이 PC", DRIVES, cx)),
        )
        .child(footer(cx))
}

/// 바닥글 — 설정 단추와 테마 토글.
fn footer(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let settings = h_flex()
        .id("settings")
        .flex_1()
        .min_w_0()
        .h(px(FOOTER_BUTTON_H))
        .px_2()
        .gap_2()
        .items_center()
        .rounded(px(ITEM_RADIUS))
        .border_1()
        .border_color(theme.input)
        .text_sm()
        .text_color(theme.sidebar_foreground)
        .hover(|style| style.bg(theme.sidebar_accent))
        .child(Icon::new(AppIcon::Settings).small().text_color(theme.muted_foreground))
        .child("설정");

    h_flex()
        .flex_shrink_0()
        .p_2()
        .gap_2()
        .items_center()
        .border_t_1()
        .border_color(theme.sidebar_border)
        .child(settings)
        .child(theme_switch(cx))
}

fn section(id: &'static str, title: &'static str, items: &[(AppIcon, &'static str)], cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .gap_0p5()
        .child(div().px_2().pb_1().text_xs().text_color(theme.muted_foreground).child(title))
        .children(items.iter().enumerate().map(|(i, &(icon, label))| {
            h_flex()
                .id((id, i))
                .h(px(ITEM_H))
                .px_2()
                .gap_2()
                .items_center()
                .rounded(px(ITEM_RADIUS))
                .text_sm()
                .text_color(theme.sidebar_foreground)
                .hover(|style| style.bg(theme.sidebar_accent))
                .child(Icon::new(icon).small().text_color(theme.muted_foreground))
                .child(label)
        }))
}
