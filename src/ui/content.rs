//! 본문 — 고른 작업공간의 두 판 목록 목업 (프로토타입: 파일 목록은 가짜 데이터).
//!
//! 판은 본문 면에 파인 우물(`theme.colors.list` — [`crate::theme`])이다. 판 사이·둘레 여백은 본문 면 그대로 —
//! 둘레는 감싸는 쪽이 준다([`super::GUTTER`]).

use super::GUTTER;
use crate::assets::AppIcon;
use crate::workspace::Workspace;
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

/// 판 머리(경로)·열 머리·행 높이.
const PANE_HEADER_H: f32 = 32.0;
const COLUMN_HEADER_H: f32 = 26.0;
const ROW_H: f32 = 26.0;
/// 판 모서리.
const PANE_RADIUS: f32 = 8.0;
/// 날짜·크기 열 폭.
const DATE_W: f32 = 140.0;
const SIZE_W: f32 = 72.0;
/// 오른쪽 판의 목업 위치.
const SECOND_PANE_LOCATION: &str = r"D:\Shared";

/// 목업 항목 — (아이콘, 이름, 수정한 날짜, 크기).
const ENTRIES: &[(AppIcon, &str, &str, &str)] = &[
    (AppIcon::Folder, "Archive", "2026-11-28 14:02", ""),
    (AppIcon::Folder, "Clients", "2026-11-30 09:41", ""),
    (AppIcon::Folder, "Reference", "2026-10-12 18:20", ""),
    (AppIcon::Folder, "Templates", "2026-09-03 11:05", ""),
    (AppIcon::FileText, "회의록 2026-11.md", "2026-11-29 16:44", "12 KB"),
    (AppIcon::FileText, "budget.xlsx", "2026-11-27 10:13", "84 KB"),
    (AppIcon::Image, "cover.png", "2026-11-21 22:37", "2.4 MB"),
    (AppIcon::Image, "DSC_0412.NEF", "2026-11-18 07:55", "28.1 MB"),
    (AppIcon::Music, "intro.flac", "2026-08-30 13:00", "31.7 MB"),
    (AppIcon::FileText, "README.txt", "2026-07-01 09:00", "2 KB"),
];

pub fn content(workspace: Option<&Workspace>, cx: &App) -> impl IntoElement {
    let location = workspace.map(|w| w.location.clone()).unwrap_or_default();
    h_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .gap(px(GUTTER))
        .child(pane("left-pane", location, true, cx))
        .child(pane("right-pane", SECOND_PANE_LOCATION.into(), false, cx))
}

fn pane(id: &'static str, location: SharedString, focused: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let border = if focused { theme.input } else { theme.border };
    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .rounded(px(PANE_RADIUS))
        .border_1()
        .border_color(border)
        // `theme.list` 은 Kit 목록 설정(같은 이름의 필드가 색을 가린다) — 색은 `colors` 에서.
        .bg(theme.colors.list)
        .overflow_hidden()
        .child(
            h_flex()
                .h(px(PANE_HEADER_H))
                .px_3()
                .gap_2()
                .items_center()
                .bg(theme.list_head)
                .text_sm()
                .child(Icon::new(AppIcon::FolderOpen).small().text_color(theme.muted_foreground))
                .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(location)),
        )
        .child(
            h_flex()
                .h(px(COLUMN_HEADER_H))
                .px_3()
                .items_center()
                .text_xs()
                .text_color(theme.muted_foreground)
                .border_b_1()
                .border_color(theme.border)
                .child(div().flex_1().child("이름"))
                .child(div().w(px(DATE_W)).child("수정한 날짜"))
                .child(div().w(px(SIZE_W)).text_right().child("크기")),
        )
        .children(ENTRIES.iter().enumerate().map(|(i, &(icon, name, date, size))| {
            h_flex()
                .id((id, i))
                .h(px(ROW_H))
                .px_3()
                .gap_2()
                .items_center()
                .text_sm()
                .hover(|style| style.bg(theme.list_hover))
                .child(Icon::new(icon).small().text_color(theme.muted_foreground))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                .child(div().w(px(DATE_W)).text_color(theme.muted_foreground).child(date))
                .child(div().w(px(SIZE_W)).text_right().text_color(theme.muted_foreground).child(size))
        }))
}
