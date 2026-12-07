//! 선반 — 파일·폴더를 잠시 올려 두었다가 한 번에 원하는 폴더로 복사·이동하는 자리 (프로토타입: 빈 상태만).
//!
//! 선반의 항목은 탭·창을 넘어 모으는 것이라 작업공간이 아니라 앱 전역에 둘 자리다 — 담기·옮기기를 붙일 때 정한다.

use super::side_panel::{SidePanel, empty_state};
use gpui::{AnyElement, App};

pub fn shelf(cx: &App) -> AnyElement {
    empty_state(
        SidePanel::Shelf.icon(),
        "선반이 비어 있습니다",
        Some("파일·폴더를 잠시 모아 두었다가\n한 번에 복사하거나 옮기세요."),
        cx,
    )
}
