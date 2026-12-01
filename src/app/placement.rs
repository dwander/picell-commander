//! 새 창을 화면 공간의 한 자리에 열 때의 모니터 고르기·자리 맞추기.
//!
//! GPUI 는 창을 열 때 받은 자리의 **가운데가 지정한 모니터 위에 없으면** 자리를 버리고 그 모니터 가운데에
//! 기본 크기로 연다(모니터를 지정하지 않으면 주 모니터). 그래서 탭을 화면 가장자리나 보조 모니터에 놓으면
//! 엉뚱한 곳에 창이 떴다. 여기서 놓은 자리가 있는 모니터를 고르고, 창이 그 작업 영역에서 시작하며 가운데가
//! 그 안에 들게 자리를 당긴다.

use crate::platform;
use gpui::{App, Bounds, DisplayId, Pixels, Point, Size, point, px};

/// 새 창을 둘 자리 — 내용 왼쪽 위(화면 공간, [`crate::platform`])와 크기(논리 px).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub origin: Point<Pixels>,
    pub size: Size<Pixels>,
}

/// 창을 열 자리를 모니터에 맞춘다.
pub struct Fitted {
    /// GPUI 에 넘길 자리 — 그 모니터의 논리 좌표.
    pub bounds: Bounds<Pixels>,
    pub display: Option<DisplayId>,
    /// 작업 영역 안으로 당긴 내용 왼쪽 위(화면 공간) — 연 뒤 정확히 이 자리로 옮긴다.
    pub origin: Point<Pixels>,
}

pub fn fit(placement: Placement, cx: &App) -> Fitted {
    let scale = platform::display_scale_at(placement.origin);
    let anchor = placement.origin / scale;
    let display = cx
        .displays()
        .into_iter()
        .find(|display| display.bounds().contains(&anchor))
        .or_else(|| cx.primary_display());
    let Some(display) = display else {
        return Fitted { bounds: Bounds::new(anchor, placement.size), display: None, origin: placement.origin };
    };
    // 작업 영역(작업 표시줄·메뉴 막대 뺀 자리) 안에서 시작하고 가운데가 그 안에 들게 — 탭줄을 잡을 수 없는
    // 화면 위 밖에 열리지 않게 하고, GPUI 가 자리를 버리지 않게 한다.
    let area = display.visible_bounds();
    let (w, h) = (placement.size.width.as_f32(), placement.size.height.as_f32());
    let (left, top) = (area.left().as_f32(), area.top().as_f32());
    let (right, bottom) = (area.right().as_f32(), area.bottom().as_f32());
    let x = anchor.x.as_f32().min(right - w / 2.0 - 1.0).max(left - w / 2.0 + 1.0);
    let y = anchor.y.as_f32().min(bottom - h / 2.0 - 1.0).max(top);
    let logical = point(px(x), px(y));
    Fitted {
        bounds: Bounds::new(logical, placement.size),
        display: Some(display.id()),
        origin: logical * scale,
    }
}
