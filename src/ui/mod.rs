//! 앱 크롬과 화면 조각.

/// 본문 여백 — 도구줄·사이드바·작업대의 둘레와 그 사이 빈칸. **감싸는 쪽이 한 번만** 준다(`CommanderWindow` 의 본문 칸):
/// 조각은 바깥 여백을 갖지 않는다 — 조각마다 여백을 두면 맞닿는 자리에서 두 배가 된다.
pub const GUTTER: f32 = 8.0;

pub mod chrome;
pub mod divider;
pub mod frame_edge;
pub mod icon_button;
pub mod label_button;
pub mod layout_memory;
pub mod resize;
pub mod sash;
pub mod sidebar;
pub mod theme_switch;
pub mod thin_scrollbar;
pub mod title_bar;
pub mod toolbar;
pub mod window_controls;
pub mod workbench;
