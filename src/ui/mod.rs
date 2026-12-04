//! 앱 크롬과 화면 조각.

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
