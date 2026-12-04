//! 틀 경계 — 타이틀바(틀)와 본문(고른 탭·도구줄) 사이에 긋는 선들. 어떤 선을 긋는지는 디자인 변형이다(사용자 설정이
//! 아니다) — 이 앱의 모습은 [`FRAME_EDGE`] 한 곳에서 고른다.
//!
//! - **경계선**(`line`) — 틀 쪽의 어두운 선.
//! - **하이라이트**(`highlight`) — 경계선 안쪽, 본문보다 한 단계 밝은 선. 본문 가장자리가 빛을 받은 듯 떠 보이게 한다.
//!
//! 둘 다 본문 가장자리에서 바깥(틀 쪽)으로 차례로 쌓인다 — 하이라이트가 본문에 붙고 그 바깥에 경계선
//! ([`EdgeLine::offset`]). 켠 것만 쌓으므로 하나를 끄면 남은 선이 본문 가장자리로 붙는다.
//!
//! 긋는 자리는 둘이다. 타이틀바가 창 폭 전체에 곧은 선을 먼저 긋고([`super::title_bar`]), 탭이 그 위에 자기 몫을
//! 긋는다(`tabs::tab_chip` — 고른 탭은 자기 윤곽을 따라 감싸고, 틀 위에 떠 있는 호버 탭은 바탕이 덮은 자리에 곧은 선을
//! 다시 긋는다). 두 쪽이 같은 값([`FrameEdge::lines`])을 읽어야 이음매가 맞는다.

use super::chrome::frame_line_width;
use crate::theme;
use gpui::{App, Hsla, Window};
use gpui_component::ActiveTheme as _;

/// 어떤 선을 긋는가.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameEdge {
    pub line: bool,
    pub highlight: bool,
}

/// 이 앱의 틀 경계 — 타이틀바와 탭줄이 같이 읽는다.
pub const FRAME_EDGE: FrameEdge = FrameEdge { line: true, highlight: true };

/// 틀 경계에 긋는 선 한 줄.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeLine {
    /// 본문 가장자리(탭 바탕 경계·타이틀바 아래 끝)에서 바깥으로 선 가운데까지 거리(논리 px).
    pub offset: f32,
    /// 두께(논리 px) — 물리 px 정수.
    pub width: f32,
    pub color: Hsla,
}

impl FrameEdge {
    /// 그을 선들 — 본문 가장자리에서 바깥으로(하이라이트 → 경계선).
    pub fn lines(self, window: &Window, cx: &App) -> Vec<EdgeLine> {
        stack(
            frame_line_width(window.scale_factor()),
            [
                (self.highlight, theme::app_colors(cx).surface_highlight),
                (self.line, cx.theme().title_bar_border),
            ],
        )
    }
}

/// 켠 선만 본문 가장자리부터 바깥으로 틈 없이 쌓는다.
fn stack(width: f32, lines: impl IntoIterator<Item = (bool, Hsla)>) -> Vec<EdgeLine> {
    let mut at = 0.0;
    lines
        .into_iter()
        .filter(|(shown, _)| *shown)
        .map(|(_, color)| {
            let line = EdgeLine { offset: at + width / 2.0, width, color };
            at += width;
            line
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shown_lines_stack_outward_without_gaps() {
        let (a, b) = (Hsla::white(), Hsla::black());
        let lines = stack(1.0, [(true, a), (true, b)]);
        assert_eq!(lines, [EdgeLine { offset: 0.5, width: 1.0, color: a }, EdgeLine { offset: 1.5, width: 1.0, color: b }]);
        // 안쪽 선을 끄면 바깥 선이 본문 가장자리로 붙는다.
        assert_eq!(stack(1.0, [(false, a), (true, b)]), [EdgeLine { offset: 0.5, width: 1.0, color: b }]);
        assert!(stack(1.0, [(false, a), (false, b)]).is_empty());
    }
}
