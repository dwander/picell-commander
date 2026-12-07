//! 사이드바 행 — 즐겨찾기·클라우드·리눅스 행과 드라이브 행이 같은 틀을 쓴다. 드라이브 행은 이름 줄 끝에 꺼내기 단추, 이름 아래에
//! 사용량 막대와 남은 자리를 한 줄 더 둔다.

use crate::assets::AppIcon;
use crate::places::{PlaceKind, Space, VolumeKind, format_size};
use crate::theme::TextSizeExt as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, SharedString, Stateful,
    Styled as _, div, px, relative,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

/// 행 최소 높이·모서리 — 드라이브 행은 두 줄이라 더 높다.
pub const ITEM_H: f32 = 28.0;
const ITEM_RADIUS: f32 = 6.0;
/// 사용량 막대 두께.
const METER_H: f32 = 3.0;
/// 사용량 막대 바탕 — 채움 색(흐린 글자색)을 이만큼 옅게 깐다.
const METER_TRACK_OPACITY: f32 = 0.22;

/// 행 하나 — 아이콘과 내용(`body`). 고른 행은 고름 덧칠 바탕에 아이콘이 강조색(작은 지시자 — 규칙 17)이다.
/// 누름은 호출부가 단다.
pub fn row(id: impl Into<ElementId>, icon: AppIcon, selected: bool, body: impl IntoElement, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let hover = theme.sidebar_accent;
    h_flex()
        .id(id)
        .min_h(px(ITEM_H))
        .px_2()
        .gap_2()
        .items_center()
        .rounded(px(ITEM_RADIUS))
        .text_sm()
        .text_color(theme.sidebar_foreground)
        .when(selected, |row| row.bg(theme.list_active))
        .when(!selected, |row| row.hover(move |style| style.bg(hover)))
        .child(Icon::new(icon).small().text_color(if selected { theme.primary } else { theme.muted_foreground }))
        .child(body)
}

/// 한 줄 이름 — 넘치면 말줄임.
pub fn name_label(name: impl Into<SharedString>) -> Div {
    div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name.into())
}

/// 드라이브 행 내용 — 이름 줄(끝에 `trailing` — 꺼내기 단추), 용량을 알면 그 아래에 사용량 막대와 남은 자리.
pub fn volume_body(
    name: impl Into<SharedString>,
    space: Option<Space>,
    trailing: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let name_line = h_flex().gap_1().items_center().child(name_label(name).flex_1()).children(trailing);
    let Some(space) = space else {
        return name_line.flex_1().min_w_0().into_any_element();
    };
    let theme = cx.theme();
    let fill = if space.is_nearly_full() { theme.danger } else { theme.muted_foreground };
    let meter = div()
        .flex_1()
        .h(px(METER_H))
        .rounded_full()
        .bg(theme.muted_foreground.opacity(METER_TRACK_OPACITY))
        .child(div().h_full().rounded_full().w(relative(space.used_fraction())).bg(fill));
    let free = div()
        .flex_shrink_0()
        .text_2xs()
        .text_color(theme.muted_foreground)
        .child(format!("{} 남음", format_size(space.free)));
    v_flex()
        .flex_1()
        .min_w_0()
        .py_0p5()
        .child(name_line)
        .child(h_flex().gap_2().items_center().child(meter).child(free))
        .into_any_element()
}

/// 자리 종류의 아이콘.
pub fn place_icon(kind: PlaceKind) -> AppIcon {
    match kind {
        PlaceKind::Home => AppIcon::House,
        PlaceKind::Desktop => AppIcon::Monitor,
        PlaceKind::Downloads => AppIcon::Download,
        PlaceKind::Documents => AppIcon::FileText,
        PlaceKind::Pictures => AppIcon::Image,
        PlaceKind::Music => AppIcon::Music,
        PlaceKind::Videos => AppIcon::Video,
        PlaceKind::Cloud => AppIcon::Cloud,
        PlaceKind::Linux => AppIcon::SquareTerminal,
    }
}

/// 볼륨 종류의 아이콘 — 내장·외장·모르는 것은 같은 디스크 아이콘이다(외장은 꺼내기 단추로 가려진다).
pub fn volume_icon(kind: VolumeKind) -> AppIcon {
    match kind {
        VolumeKind::Usb => AppIcon::Usb,
        VolumeKind::Sd => AppIcon::CardSim,
        VolumeKind::Network => AppIcon::Server,
        VolumeKind::Cloud => AppIcon::Cloud,
        VolumeKind::Optical => AppIcon::Disc,
        VolumeKind::Internal | VolumeKind::External | VolumeKind::Unknown => AppIcon::HardDrive,
    }
}
