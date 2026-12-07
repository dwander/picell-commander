//! 미리보기 — 초점 판에서 고른 항목. 하나면 그 항목의 모습과 정보, 여럿이면 개수, 없으면 안내.

use super::file_pane::Entry;
use super::side_panel::{SidePanel, empty_state};
use crate::assets::AppIcon;
use gpui::{AnyElement, App, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

/// 항목 아이콘 한 변 — 실제 미리보기(이미지·문서)가 붙을 자리.
const HERO_ICON: f32 = 64.0;
/// 정보 줄의 이름 칸 폭.
const LABEL_W: f32 = 72.0;

/// `selected` — 초점 판에서 고른 항목 수, `single` — 꼭 하나면 그 항목.
pub fn preview(selected: usize, single: Option<&Entry>, cx: &App) -> AnyElement {
    match single {
        Some(entry) => details(entry, cx),
        None if selected > 0 => empty_state(AppIcon::Copy, format!("항목 {selected}개를 골랐습니다"), None, cx),
        None => empty_state(SidePanel::Preview.icon(), "미리 볼 항목을 고르세요", None, cx),
    }
}

fn details(entry: &Entry, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let row = |label: &'static str, value: &'static str| {
        h_flex()
            .gap_2()
            .text_xs()
            .child(div().w(px(LABEL_W)).flex_shrink_0().text_color(theme.muted_foreground).child(label))
            .child(div().min_w_0().overflow_hidden().text_ellipsis().child(value))
    };

    v_flex()
        .size_full()
        .p_4()
        .gap_4()
        .child(
            v_flex()
                .py_6()
                .gap_3()
                .items_center()
                .child(Icon::new(entry.icon).size(px(HERO_ICON)).text_color(theme.muted_foreground))
                .child(div().max_w_full().text_sm().text_center().child(entry.name)),
        )
        .child(
            v_flex()
                .gap_1p5()
                .child(row("종류", entry.kind))
                .child(row("수정한 날짜", entry.modified))
                .children((!entry.size.is_empty()).then(|| row("크기", entry.size))),
        )
        .into_any_element()
}
