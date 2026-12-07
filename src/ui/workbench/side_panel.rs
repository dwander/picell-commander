//! 오른쪽 패널 — 판 줄 오른쪽 끝에 여는 칸. 명령 모음 오른쪽 끝의 토글이나 패널 머리의 닫기로 열고 닫는다.
//!
//! 패널은 판 옆에 차례로 선다([`SidePanel::ALL`] 순서 — 여는 순서와 무관하게 늘 같은 자리). 새 패널은 여기에 종류를 더하고
//! 몸통 하나를 둔다 — 머리(아이콘·제목·닫기)와 폭은 이 틀이 맡는다.

use super::Workbench;
use super::file_pane::PANE_HEADER_H;
use crate::assets::AppIcon;
use crate::ui::divider::Divider;
use crate::ui::icon_button::icon_button;
use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

/// 빈 상태 아이콘 한 변.
const EMPTY_ICON: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidePanel {
    /// 선반 — 파일·폴더를 잠시 올려 두었다가 한 번에 원하는 폴더로 복사·이동하는 자리([`super::shelf`]).
    Shelf,
    /// 미리보기 — 초점 판에서 고른 항목([`super::preview`]).
    Preview,
}

impl SidePanel {
    /// 판 옆에 서는 차례.
    pub const ALL: [Self; 2] = [Self::Shelf, Self::Preview];

    pub fn title(self) -> &'static str {
        match self {
            Self::Shelf => "선반",
            Self::Preview => "미리보기",
        }
    }

    pub fn icon(self) -> AppIcon {
        match self {
            Self::Shelf => AppIcon::Inbox,
            Self::Preview => AppIcon::Eye,
        }
    }

    /// 패널 폭.
    fn width(self) -> f32 {
        match self {
            Self::Shelf => 240.0,
            Self::Preview => 280.0,
        }
    }

    /// 패널마다 하나씩인 요소의 id — `role` 은 그 요소가 하는 일(닫기·토글).
    pub fn element_id(self, role: &'static str) -> ElementId {
        (role, self as usize).into()
    }
}

/// 패널 틀 — 머리(아이콘·제목·닫기) 아래 몸통.
pub fn side_panel(panel: SidePanel, body: AnyElement, cx: &Context<Workbench>) -> impl IntoElement {
    let theme = cx.theme();
    let close = icon_button(panel.element_id("panel-close"), AppIcon::X, theme.list_hover)
        .text_color(theme.muted_foreground)
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_panel(panel, cx)));

    v_flex()
        .w(px(panel.width()))
        .flex_shrink_0()
        .h_full()
        .overflow_hidden()
        .child(
            h_flex()
                .flex_shrink_0()
                .h(px(PANE_HEADER_H))
                .pl_3()
                .pr_0p5()
                .gap_2()
                .items_center()
                .text_sm()
                .child(Icon::new(panel.icon()).small().text_color(theme.muted_foreground))
                .child(div().flex_1().child(panel.title()))
                .child(close),
        )
        // 판 머리 밑선과 한 줄로 이어진다.
        .child(Divider::horizontal().in_well())
        .child(div().flex_1().min_h_0().child(body))
}

/// 빈 상태 — 몸통 가운데에 아이콘·제목·설명. 선반·미리보기가 같이 쓴다. 설명은 줄을 `\n` 으로 직접 나눈다 — 한글을
/// 글자 단위로 끊어 어절 중간에서 줄이 바뀐다.
pub fn empty_state(icon: AppIcon, title: impl Into<SharedString>, description: Option<&'static str>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    v_flex()
        .size_full()
        .px_4()
        .gap_2()
        .items_center()
        .justify_center()
        .text_center()
        .child(Icon::new(icon).size(px(EMPTY_ICON)).text_color(theme.muted_foreground))
        .child(div().text_sm().child(title.into()))
        .children(
            description
                .map(|text| div().text_xs().text_color(theme.muted_foreground).child(text)),
        )
        .into_any_element()
}
