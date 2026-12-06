//! 앱 크롬과 화면 조각.

/// 본문 여백 — 도구줄·사이드바·판의 둘레와 그 사이 빈칸. **감싸는 쪽이 한 번만** 준다(`CommanderWindow` 의 본문 칸,
/// 본문의 판 사이): 조각은 바깥 여백을 갖지 않는다 — 조각마다 여백을 두면 맞닿는 자리에서 두 배가 된다.
pub const GUTTER: f32 = 8.0;

pub mod chrome;
pub mod content;
#[expect(dead_code, reason = "구분선 규칙(CLAUDE.md 규칙 22)의 표준 부품 — 지금은 긋는 자리가 없다")]
pub mod divider;
pub mod frame_edge;
pub mod icon_button;
pub mod sidebar;
pub mod theme_switch;
pub mod title_bar;
pub mod toolbar;
pub mod window_controls;
