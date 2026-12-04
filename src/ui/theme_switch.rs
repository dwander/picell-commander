//! 테마 토글 — 해와 달이 나란히 놓인 알약 모양 스위치. 지금 외관 쪽에 손잡이가 앉고, 어디를 눌러도 뒤집힌다.
//!
//! 아이콘 하나짜리 토글은 "지금 모습" 인지 "누르면 될 모습" 인지 헷갈린다 — 둘 다 보여 주고 손잡이로 지금을 가리킨다.

use crate::assets::AppIcon;
use crate::theme;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};

/// 손잡이(칸) 한 변.
const KNOB: f32 = 24.0;
/// 테두리 안쪽에서 손잡이까지 여백 — 스위치 높이 = 손잡이 + 2 × (여백 + 테두리 1).
const INSET: f32 = 2.0;
/// 마우스가 올라갔을 때 바탕 — 손잡이 색을 이만큼만 깔아 손잡이와 갈린다.
const HOVER_ALPHA: f32 = 0.5;

pub fn theme_switch(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let dark = theme.is_dark();
    let (knob, edge, on, off) = (theme.sidebar_accent, theme.input, theme.foreground, theme.muted_foreground);
    let cell = |icon: AppIcon, current: bool| {
        div()
            .size(px(KNOB))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            // 밝은 테마는 손잡이 면이 바탕과 거의 같아 테두리로 가른다.
            .when(current, |cell| cell.bg(knob).border_1().border_color(edge))
            .child(Icon::new(icon).small().text_color(if current { on } else { off }))
    };

    h_flex()
        .id("theme-switch")
        .flex_shrink_0()
        .p(px(INSET))
        .rounded_full()
        .border_1()
        .border_color(edge)
        .hover(move |style| style.bg(knob.opacity(HOVER_ALPHA)))
        .on_click(|_, _, cx| theme::toggle_mode(cx))
        .child(cell(AppIcon::Sun, !dark))
        .child(cell(AppIcon::Moon, dark))
}
