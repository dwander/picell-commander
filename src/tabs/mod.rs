//! 작업공간 탭 — 타이틀바의 크롬식 탭줄과 창을 넘나드는 탭 끌기.
//!
//! | 파일 | 맡은 일 |
//! |---|---|
//! | [`tab_list`] | 창 하나의 탭 순서·고른 탭 (순수 상태) |
//! | [`layout`] | 탭줄 자리·탭 폭·끼울 칸 계산 (순수 함수) |
//! | [`shape`] | 탭 모양 벡터 경로 (헤일로·틀 경계선 윤곽) |
//! | [`tween`] | 자리를 옮기는 탭의 미끄러짐 |
//! | [`tab_chip`] | 탭 한 장의 그림 — 탭줄·고스트 공용 |
//! | [`strip`] | 창마다의 탭줄 뷰 |
//! | [`drag`] | 창을 넘나드는 끌기 판정·놓기 |
//! | [`ghost`] | 창 밖에서 커서를 따라다니는 탭 모양 팝업 창 |
//! | [`hosts`] | 탭줄을 가진 창 명부 (겹친 창 순서) |

pub mod drag;
mod ghost;
pub mod hosts;
pub mod layout;
mod shape;
mod strip;
mod tab_chip;
mod tab_list;
mod tween;

pub use strip::TabStrip;
pub use tab_list::TabList;

use crate::workspace::WorkspaceId;
use gpui::{App, Entity, Window};

/// 탭 끌기 상태를 준비한다 — 첫 창보다 먼저.
pub fn init(cx: &mut App) {
    drag::init(cx);
}

/// 떠 있는 창의 탭줄 자리 — 타이틀바·탭줄·끌기 판정이 같은 값을 본다.
pub fn strip_geometry(window: &Window) -> layout::StripGeometry {
    layout::StripGeometry::for_window(window.viewport_size().width.as_f32(), window.is_fullscreen())
}

/// 창의 탭 목록에서 탭을 뺀다 — 목록이 비면 그 창을 닫고 `true`. 탭 닫기와 다른 창으로 옮기기가 같이 쓴다.
fn remove_tab(list: &Entity<TabList>, tab: WorkspaceId, window: &mut Window, cx: &mut App) -> bool {
    let empty = list.update(cx, |list, cx| {
        list.remove(tab);
        cx.notify();
        list.is_empty()
    });
    if empty {
        window.remove_window();
    }
    empty
}
