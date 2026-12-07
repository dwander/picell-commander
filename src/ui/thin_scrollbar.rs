//! 얇은 세로 스크롤 막대 — 사이드바와 판 목록이 같이 쓴다. 쉴 때 4px, 마우스를 올리거나 끌 때 6px 손잡이가 [`SCROLLBAR_LANE`]
//! 폭 자리 가운데에 선다. 넘치면 늘 보이고(`Always`), 넘치지 않으면 Kit 이 알아서 숨긴다.
//!
//! 막대는 스크롤 자리를 덮는 겹 위에 서므로 내용이 그 자리를 비워 둬야 덮이지 않는다 — 판은 늘 비우고, 사이드바는 넘칠 때만
//! 비운다.

use gpui::{IntoElement, ParentElement as _, ScrollHandle, Styled as _, div, px};
use gpui_component::scroll::{Scrollbar, ScrollbarMode, ScrollbarThumbStyle};

/// 막대 자리 폭.
pub const SCROLLBAR_LANE: f32 = 10.0;
/// 손잡이 — 쉴 때와 마우스를 올렸을 때(끌 때)의 폭, 자리 오른쪽 끝에서 띄우는 여백. 둘 다 자리 가운데에 선다.
const THUMB_W: f32 = 4.0;
const THUMB_INSET: f32 = 3.0;
const THUMB_HOVER_W: f32 = 6.0;
const THUMB_HOVER_INSET: f32 = 2.0;

/// `handle` 로 스크롤하는 자리를 덮는 겹과 그 위의 막대 — 스크롤 자리와 같은 부모(relative)의 자식으로 둔다.
pub fn thin_scrollbar(id: &'static str, handle: &ScrollHandle) -> impl IntoElement {
    let scrollbar = Scrollbar::vertical(handle).id(id).mode(ScrollbarMode::Always).viewport_from_layout().styles(|styles| {
        // 마우스를 올렸을 때와 끌 때는 같은 굵은 손잡이.
        let wide = |thumb: ScrollbarThumbStyle| {
            thumb.width(px(THUMB_HOVER_W)).inset(px(THUMB_HOVER_INSET)).radius(px(THUMB_HOVER_W / 2.0))
        };
        styles
            .track(|track| track.width(px(SCROLLBAR_LANE)))
            .thumb(|thumb| thumb.width(px(THUMB_W)).inset(px(THUMB_INSET)).radius(px(THUMB_W / 2.0)))
            .thumb_hover(wide)
            .thumb_active(wide)
    });
    div().absolute().inset_0().child(scrollbar)
}
