//! 고스트 — 탭을 창 밖으로 끌어냈을 때 커서에 붙어 다니는 탭 모양의 작은 OS 창.
//!
//! GPUI 의 끌기 미리보기는 창 안에만 그려진다. 창 경계를 넘어서도 탭 모양 그대로 따라오게 하려고, 배경이
//! 투명하고 항상 위에 뜨며 포커스를 받지 않는 팝업 창(`WindowKind::PopUp`)에 탭 한 장([`TabChip`])만 그린다.
//! 끌기를 시작한 창이 마우스를 붙잡고 있으므로 고스트는 입력을 받을 일이 없다 — 위치만 옮긴다.
//!
//! 크기는 탭줄에 있을 때와 같고, 이어 붙을 아래 면이 없으니 헤일로 없이 네 모서리를 같게 둥글린다
//! ([`TabChip::floating`]).

use super::layout::{TAB_COMPACT_W, TAB_H};
use super::shape::TOP_RADIUS;
use super::tab_chip::{TabChip, TabTone};
use crate::app::Placement;
use crate::platform;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, IntoElement, ParentElement as _, Pixels, Point,
    Render, SharedString, Styled as _, Window, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, div, point, px, size,
};
use gpui_component::ActiveTheme as _;

/// 탭 둘레 여백 — 그림자가 번질 자리.
const PAD: f32 = 16.0;

/// 고스트 창 내용 왼쪽 위(화면 공간) — 커서에서 잡은 지점(`grab`, 탭 몸통 왼쪽 위 기준)과 여백을 뺀다.
/// 그래야 탭 몸통이 끌기 전과 같은 자리에서 커서를 문다. 잡은 지점은 커서가 있는 모니터의 배율로 옮긴다.
fn origin_for(cursor: Point<Pixels>, grab: Point<Pixels>) -> Point<Pixels> {
    cursor - (grab + point(px(PAD), px(PAD))) * platform::display_scale_at(cursor)
}

/// 고스트 창을 연다 — 창은 다음 틱에 열리고([`crate::app::when_opened`]) 연 창은 `opened` 가 받는다.
/// 실패하면(플랫폼이 팝업을 못 만들면) `None` — 고스트 없이 끌기만 계속된다.
pub fn open(
    title: SharedString,
    tab_width: f32,
    cursor: Point<Pixels>,
    grab: Point<Pixels>,
    cx: &mut App,
    opened: impl FnOnce(Option<AnyWindowHandle>, &mut App) + 'static,
) {
    let origin = origin_for(cursor, grab);
    let window_size = size(px(tab_width + 2.0 * PAD), px(TAB_H + 2.0 * PAD));
    // 커서가 있는 모니터에 연다 — 화면 가장자리에서 GPUI 가 자리를 버리지 않게 모니터 안으로 당긴 자리로 열고,
    // 연 뒤에 정확한 자리(화면 밖으로 조금 나가도 된다)로 옮긴다.
    let fitted = crate::app::fit(Placement { origin, size: window_size, anchor: cursor, maximized: false }, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(fitted.bounds)),
        display_id: fitted.display,
        titlebar: None,
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let task = cx.open_window(options, move |window, cx| {
        platform::set_overlay(window);
        platform::move_window(window, origin, cx);
        cx.new(|_| GhostTab { title, tab_width })
    });
    crate::app::when_opened(task, cx, |result, cx| opened(result.ok().map(Into::into), cx));
}

/// 고스트 창을 커서 자리로 옮긴다.
pub fn move_to(handle: AnyWindowHandle, cursor: Point<Pixels>, grab: Point<Pixels>, cx: &mut App) {
    let origin = origin_for(cursor, grab);
    let _ = handle.update(cx, |_, window, cx| platform::move_window(window, origin, cx));
}

/// 고스트를 보이거나 감춘다 — 다른 탭줄 위에서는 그 탭줄이 탭을 직접 그린다.
pub fn set_shown(handle: AnyWindowHandle, shown: bool, cx: &mut App) {
    let _ = handle.update(cx, |_, window, _| platform::set_cloaked(window, !shown));
}

/// 고스트 창을 닫는다.
pub fn close(handle: AnyWindowHandle, cx: &mut App) {
    let _ = handle.update(cx, |_, window, _| window.remove_window());
}

/// 고스트 창의 내용 — 떠 있는 탭 한 장 + 그림자.
struct GhostTab {
    title: SharedString,
    tab_width: f32,
}

impl Render for GhostTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .size_full()
            .p(px(PAD))
            .font_family(theme.font_family.clone())
            .child(
                div()
                    .relative()
                    .w(px(self.tab_width))
                    .h(px(TAB_H))
                    .child(div().absolute().size_full().rounded(px(TOP_RADIUS)).shadow_lg())
                    .child(
                        TabChip::new("ghost-tab", self.title.clone(), TabTone::Active)
                            .floating(true)
                            .compact(self.tab_width < TAB_COMPACT_W),
                    ),
            )
    }
}
