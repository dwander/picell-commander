//! 상태줄 — 작업대 맨 아래. 초점 판의 폴더 이름·항목 수·고른 수.

use crate::assets::AppIcon;
use gpui::prelude::FluentBuilder as _;
use gpui::{App, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};

/// 상태줄 높이.
const STATUS_BAR_H: f32 = 28.0;

/// `folder` — 초점 판의 폴더 이름, `total` — 그 판의 항목 수, `selected` — 고른 수.
pub fn status_bar(folder: SharedString, total: usize, selected: usize, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let dot = || div().text_color(theme.muted_foreground).child("·");
    h_flex()
        .flex_shrink_0()
        .h(px(STATUS_BAR_H))
        .px_3()
        .gap_2()
        .items_center()
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(Icon::new(AppIcon::FolderOpen).xsmall())
        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(folder))
        .child(dot())
        .child(format!("항목 {total}개"))
        .when(selected > 0, |bar| bar.child(dot()).child(div().text_color(theme.foreground).child(format!("{selected}개 선택됨"))))
}
