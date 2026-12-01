//! 새 창을 화면 공간의 한 자리에 열 때의 모니터 고르기·자리 맞추기.
//!
//! GPUI 는 창을 열 때 받은 자리의 **가운데가 지정한 모니터 위에 없으면** 자리를 버리고 그 모니터 가운데에
//! 기본 크기로 연다(모니터를 지정하지 않으면 주 모니터). 그래서 탭을 화면 가장자리나 보조 모니터에 놓으면
//! 엉뚱한 곳에 창이 떴다. 여기서 놓은 자리가 있는 모니터의 작업 영역 안으로 자리를 당기고, GPUI 에는 받아들일
//! 자리로 연 뒤 정확한 자리로 옮긴다([`crate::platform::move_window`]).

use crate::platform;
use gpui::{App, Bounds, DisplayId, Pixels, Point, Size, point, px};

/// 새 창을 둘 자리 — 내용 왼쪽 위(화면 공간, [`crate::platform`])와 크기(논리 px).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub origin: Point<Pixels>,
    pub size: Size<Pixels>,
    /// 모니터를 고르는 점(화면 공간) — 탭을 놓은 자리(커서). 왼쪽 위로 고르면 모니터 경계 근처에 놓을 때 창이 옆 모니터에
    /// 열렸다(주 모니터 왼쪽 끝에 놓았는데 왼쪽 보조 모니터에 열림, 맥 세션 실측).
    pub anchor: Point<Pixels>,
}

/// 창을 열 자리를 모니터에 맞춘 결과.
pub struct Fitted {
    /// GPUI 에 넘길 자리 — 모니터를 골랐으면 그 모니터의 논리 좌표, 아니면 주 모니터 가운데(연 뒤 옮긴다).
    pub bounds: Bounds<Pixels>,
    pub display: Option<DisplayId>,
    /// 작업 영역 안으로 당긴 내용 왼쪽 위(화면 공간) — 연 뒤 정확히 이 자리로 옮긴다.
    pub origin: Point<Pixels>,
}

pub fn fit(placement: Placement, cx: &App) -> Fitted {
    let scale = platform::display_scale_at(placement.anchor);
    let (w, h) = (placement.size.width.as_f32() * scale, placement.size.height.as_f32() * scale);
    // 놓은 자리가 있는 모니터의 작업 영역(작업 표시줄·메뉴 막대·Dock 뺀 자리) 안에서 시작하고 가운데가 그 안에 들게 — 탭줄을
    // 잡을 수 없는 화면 위 밖에 열리지 않게 하고, GPUI 가 자리를 버리지 않게 한다.
    let origin = match platform::work_area_at(placement.anchor) {
        Some(area) => clamp_into(placement.origin, (w, h), area),
        None => placement.origin,
    };
    let display = platform::gpui_display_at(placement.anchor, cx);
    let bounds = match display {
        Some(_) => Bounds::new(origin / scale, placement.size),
        None => Bounds::centered(None, placement.size, cx),
    };
    Fitted { bounds, display, origin }
}

/// 크기 `(w, h)`(화면 공간) 창의 왼쪽 위 `origin` 을 `area` 안으로 당긴다 — 위 끝은 작업 영역 안, 가운데는 작업 영역 안.
fn clamp_into(origin: Point<Pixels>, (w, h): (f32, f32), area: Bounds<Pixels>) -> Point<Pixels> {
    let (left, top) = (area.left().as_f32(), area.top().as_f32());
    let (right, bottom) = (area.right().as_f32(), area.bottom().as_f32());
    let x = origin.x.as_f32().min(right - w / 2.0 - 1.0).max(left - w / 2.0 + 1.0);
    let y = origin.y.as_f32().min(bottom - h / 2.0 - 1.0).max(top);
    point(px(x), px(y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn area() -> Bounds<Pixels> {
        // 왼쪽에 있는 보조 모니터처럼 원점이 음수인 작업 영역.
        Bounds::new(point(px(-2560.0), px(-450.0)), size(px(2560.0), px(2112.0)))
    }

    #[test]
    fn inside_stays_put() {
        let p = point(px(-2000.0), px(0.0));
        assert_eq!(clamp_into(p, (1180.0, 760.0), area()), p);
    }

    #[test]
    fn pulls_center_back_inside_and_top_below_area_top() {
        let p = clamp_into(point(px(500.0), px(-900.0)), (1180.0, 760.0), area());
        assert!(p.x.as_f32() + 590.0 < 0.0, "가운데가 작업 영역 안: {p:?}");
        assert_eq!(p.y, px(-450.0));
        let p = clamp_into(point(px(-2560.0 - 1000.0), px(1600.0)), (1180.0, 760.0), area());
        assert!(p.x.as_f32() + 590.0 > -2560.0);
        assert!(p.y.as_f32() + 380.0 < -450.0 + 2112.0);
    }
}
