//! 구분선 — 본문 면을 나누는 겹선: 경계선 한 줄과 그 아래·오른쪽의 하이라이트. 본문 면을 나누는 선은 늘 이것으로 긋는다
//! (CLAUDE.md 규칙 22 — 한쪽 테두리 `.border_b_1()` 등은 소스 규칙이 막는다).
//!
//! 하이라이트는 탭 윤곽의 것과 연동된다 — 같은 색([`crate::theme::AppColors::surface_highlight`])이고, 틀 경계의
//! 하이라이트를 끄면([`super::frame_edge::FRAME_EDGE`]) 구분선도 경계선 한 줄만 남는다. 디자인 변형을 한 곳에서 고른다.
//!
//! 빛은 위·왼쪽에서 온다고 본다 — 하이라이트는 경계선의 아래·오른쪽, 곧 아래·오른쪽 면의 위·왼쪽 가장자리에 선다. 틀
//! 경계에서 하이라이트가 고른 탭(틀 아래 면) 쪽에 서는 것과 같은 규칙이다.
//!
//! 우물(작업대 — [`super::workbench`]) 안의 선은 [`Divider::in_well`] — 하이라이트 없는 한 줄([`crate::theme::AppColors::well_line`]).
//! 하이라이트는 본문 면 기준 색이라 우물에 맞지 않는다. 입력칸(주소줄 — [`super::toolbar`]) 안의 선은 [`Divider::in_field`] —
//! 입력칸 테두리 색(`input`) 한 줄. 입력칸은 본문에서 파인 면이라 본문 경계선·우물 선이 그 위에서 거의 안 보인다.
//!
//! Kit `Divider` 는 한 줄뿐이라 따로 둔다. 선 굵기는 크롬의 다른 선과 같다([`super::chrome::hairline_width`]).

use super::chrome::hairline_width;
use super::frame_edge::FRAME_EDGE;
use crate::theme;
use gpui::{App, Axis, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div, px};
use gpui_component::ActiveTheme as _;

/// 구분선 하나. 가로선은 부모 폭을, 세로선은 부모 높이를 채운다. 두께는 선 수 × 가는 선.
#[derive(IntoElement)]
pub struct Divider {
    axis: Axis,
    surface: Surface,
}

/// 선이 놓이는 면 — 면마다 선의 겹과 색이 다르다.
#[derive(Clone, Copy)]
enum Surface {
    /// 본문 — 경계선과 (틀 경계와 연동되는) 하이라이트.
    Body,
    /// 우물 — 하이라이트 없는 한 줄.
    Well,
    /// 입력칸 — 입력칸 테두리 색 한 줄.
    Field,
}

impl Divider {
    /// 가로로 뻗는 선 — 위아래 면을 나눈다.
    pub fn horizontal() -> Self {
        Self { axis: Axis::Horizontal, surface: Surface::Body }
    }

    /// 세로로 뻗는 선 — 좌우 면을 나눈다.
    pub fn vertical() -> Self {
        Self { axis: Axis::Vertical, surface: Surface::Body }
    }

    /// 우물 안에 긋는다 — 하이라이트 없는 한 줄.
    pub fn in_well(mut self) -> Self {
        self.surface = Surface::Well;
        self
    }

    /// 입력칸 안에 긋는다 — 입력칸 테두리 색 한 줄.
    pub fn in_field(mut self) -> Self {
        self.surface = Surface::Field;
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let width = px(hairline_width(window.scale_factor()));
        // 위·왼쪽부터: 경계선 → 하이라이트.
        let colors = match self.surface {
            Surface::Body if FRAME_EDGE.highlight => vec![cx.theme().border, theme::app_colors(cx).surface_highlight],
            Surface::Body => vec![cx.theme().border],
            Surface::Well => vec![theme::app_colors(cx).well_line],
            Surface::Field => vec![cx.theme().input],
        };
        let axis = self.axis;
        let lines = colors.into_iter().map(move |color| {
            let line = div().flex_shrink_0().bg(color);
            match axis {
                Axis::Horizontal => line.w_full().h(width),
                Axis::Vertical => line.h_full().w(width),
            }
        });
        let container = div().flex().flex_shrink_0();
        match axis {
            Axis::Horizontal => container.flex_col().w_full(),
            Axis::Vertical => container.flex_row().h_full(),
        }
        .children(lines)
    }
}
