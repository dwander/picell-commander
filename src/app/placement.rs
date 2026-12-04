//! 새 창을 화면 공간의 한 자리에 열 때의 모니터 고르기·자리 맞추기, 처음 여는 창과 [새 창] 의 자리 정하기.
//!
//! GPUI 는 창을 열 때 받은 자리의 **가운데가 지정한 모니터 위에 없으면** 자리를 버리고 그 모니터 가운데에
//! 기본 크기로 연다(모니터를 지정하지 않으면 주 모니터). 그래서 탭을 화면 가장자리나 보조 모니터에 놓으면
//! 엉뚱한 곳에 창이 떴다. 여기서 놓은 자리가 있는 모니터의 작업 영역 안으로 자리를 당기고, GPUI 에는 받아들일
//! 자리로 연 뒤 정확한 자리로 옮긴다([`crate::platform::move_window`]).

use super::min_window_size;
use crate::platform;
use gpui::{App, Bounds, DisplayId, Pixels, Point, Size, point, px, size};

// ── 처음 여는 창의 크기 (기억한 배치가 없을 때) — 파일 관리자라 화면을 다 덮지 않는 값으로 잡았다 ──
/// 사방 여백 — 작업 영역 **짧은 변**의 이 비율. 비율이라 작은 화면에선 여백도 작아져 자연히 화면을 꽉 채운다.
const INITIAL_INSET_RATIO: f32 = 0.05;
/// 큰 화면에서 창이 무한정 커지지 않게 하는 상한(px).
const INITIAL_CAP_W: f32 = 1440.0;
const INITIAL_CAP_H: f32 = 900.0;
/// 다만 아주 큰 화면(4K 를 100% 배율로 쓰는 등)에서는 절대 상한만 걸면 되레 작아 보인다 — 작업 영역의 이 비율까지는 따라 올린다.
const INITIAL_CAP_MIN_RATIO: f32 = 0.5;
/// 가로가 세로의 이 배를 넘지 않게 — 울트라와이드에서 폭만 늘어난 창을 막는다.
const INITIAL_MAX_ASPECT: f32 = 1.7;

/// 자동화 인스턴스의 첫 창 크기 — 시험 좌표가 화면 크기를 타지 않게 늘 같다.
const AUTOMATION_W: f32 = 1180.0;
const AUTOMATION_H: f32 = 760.0;

/// [새 창] 을 지금 창에서 비켜 놓는 거리(논리 px) — 두 창의 탭줄이 계단처럼 보일 만큼.
const CASCADE_STEP: f32 = 28.0;

/// 새 창을 둘 자리 — 내용 왼쪽 위(화면 공간, [`crate::platform`])와 크기(논리 px).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub origin: Point<Pixels>,
    pub size: Size<Pixels>,
    /// 모니터를 고르는 점(화면 공간) — 탭을 놓은 자리(커서). 왼쪽 위로 고르면 모니터 경계 근처에 놓을 때 창이 옆 모니터에
    /// 열렸다(주 모니터 왼쪽 끝에 놓았는데 왼쪽 보조 모니터에 열림, 맥 세션 실측).
    pub anchor: Point<Pixels>,
    /// 최대화로 연다 — `origin`·`size` 는 최대화를 풀었을 때 돌아갈 자리다.
    pub maximized: bool,
}

impl Placement {
    /// 크기 `size` 창을 주 모니터 작업 영역 가운데에. 모니터를 못 읽으면 `None`.
    pub fn centered(size: Size<Pixels>, cx: &App) -> Option<Self> {
        let (anchor, area) = primary_work_area(cx)?;
        let scale = platform::display_scale_at(anchor);
        let size = fit_size(size, area.size / scale);
        let origin = area.center() - point(size.width, size.height) * (scale / 2.0);
        Some(Self { origin, size, anchor, maximized: false })
    }

    /// 기억한 배치가 없을 때 첫 창을 둘 자리 — 주 모니터 크기에 맞춘 크기로 가운데에.
    pub fn initial(cx: &App) -> Option<Self> {
        let (anchor, area) = primary_work_area(cx)?;
        let size = if crate::dev_automation::enabled() {
            size(px(AUTOMATION_W), px(AUTOMATION_H))
        } else {
            initial_size_for(area.size / platform::display_scale_at(anchor))
        };
        Self::centered(size, cx)
    }

    /// 이 자리의 창 옆에 새 창을 둘 자리 — 한 칸 비킨다. 최대화 창은 비킬 자리가 없어 그대로다.
    pub fn cascaded(self) -> Self {
        if self.maximized {
            return self;
        }
        let Some(area) = platform::work_area_at(self.anchor) else {
            return self;
        };
        let scale = platform::display_scale_at(self.anchor);
        Self { origin: cascade_origin(self.origin, self.size.map(|v| v * scale), CASCADE_STEP * scale, area), ..self }
    }
}

/// 모니터 틀을 못 읽어 창 자리를 모를 때 쓰는 크기 — GPUI 가 아는 주 모니터 크기로 첫 창 규칙([`initial_size_for`])을 따른다.
pub fn fallback_size(cx: &App) -> Size<Pixels> {
    cx.primary_display().map_or_else(min_window_size, |display| initial_size_for(display.visible_bounds().size))
}

/// 주 모니터의 한 점(가운데)과 작업 영역 — 화면 공간.
fn primary_work_area(cx: &App) -> Option<(Point<Pixels>, Bounds<Pixels>)> {
    let anchor = platform::display_frame(cx.primary_display()?.id())?.center();
    Some((anchor, platform::work_area_at(anchor)?))
}

/// 첫 창 크기 규칙 — 작업 영역(논리 px)만 보고 정한다. **작은 화면은 꽉 차게, 큰 화면은 적당히 크게.**
/// (picell-gpui `window_placement::initial_size_for` 와 같은 식, 상한은 이 앱 값.)
fn initial_size_for(work: Size<Pixels>) -> Size<Pixels> {
    let inset = work.width.min(work.height) * INITIAL_INSET_RATIO * 2.0;
    let cap_w = px(INITIAL_CAP_W).max(work.width * INITIAL_CAP_MIN_RATIO);
    let cap_h = px(INITIAL_CAP_H).max(work.height * INITIAL_CAP_MIN_RATIO);
    let height = (work.height - inset).min(cap_h);
    let width = (work.width - inset).min(cap_w).min(height * INITIAL_MAX_ASPECT);
    fit_size(size(width, height), work)
}

/// 창 크기를 작업 영역(둘 다 논리 px) 안으로 줄인다 — 창 최소 크기 아래로는 줄이지 않는다.
fn fit_size(wanted: Size<Pixels>, work: Size<Pixels>) -> Size<Pixels> {
    wanted.min(&work).max(&min_window_size())
}

/// `step` 만큼 오른쪽 아래로 비킨 자리. 크기 `size` 창이 작업 영역을 벗어나는 축은 그 축의 처음으로 돌아간다(모두 화면 공간) —
/// [새 창] 을 거듭해도 창이 화면 밖으로 흘러가지 않는다.
fn cascade_origin(origin: Point<Pixels>, size: Size<Pixels>, step: f32, area: Bounds<Pixels>) -> Point<Pixels> {
    let next = origin + point(px(step), px(step));
    point(
        if next.x + size.width <= area.right() { next.x } else { area.left() },
        if next.y + size.height <= area.bottom() { next.y } else { area.top() },
    )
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
    let area = platform::work_area_at(placement.anchor);
    // 모니터보다 큰 창은 줄인다 — 해상도가 낮아졌거나 더 작은 모니터에 여는 경우. 최소 크기는 탭 창만의 것이라 여기서 걸지
    // 않는다(고스트도 이 길로 연다 — [`super::open_window`] 가 건다).
    let size = area.map_or(placement.size, |area| placement.size.min(&(area.size / scale)));
    let (w, h) = (size.width.as_f32() * scale, size.height.as_f32() * scale);
    // 놓은 자리가 있는 모니터의 작업 영역(작업 표시줄·메뉴 막대·Dock 뺀 자리) 안에서 시작하고 가운데가 그 안에 들게 — 탭줄을
    // 잡을 수 없는 화면 위 밖에 열리지 않게 하고, GPUI 가 자리를 버리지 않게 한다.
    let origin = match area {
        Some(area) => clamp_into(placement.origin, (w, h), area),
        None => placement.origin,
    };
    let display = platform::gpui_display_at(placement.anchor, cx);
    let bounds = match display {
        Some(_) => Bounds::new(platform::gpui_window_origin(origin, scale), size),
        None => Bounds::centered(None, size, cx),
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

    #[test]
    fn initial_size_fills_small_screens_and_stays_moderate_on_large_ones() {
        let initial = |w: f32, h: f32| initial_size_for(size(px(w), px(h)));
        // 작은 노트북 — 세로를 거의 채운다.
        let small = initial(1366.0, 728.0);
        assert!(small.height >= px(728.0 * 0.85) && small.width <= px(1366.0), "{small:?}");
        // 1080p·1440p — 상한에 걸려 화면을 다 덮지 않는다.
        assert_eq!(initial(1920.0, 1040.0), size(px(INITIAL_CAP_W), px(INITIAL_CAP_H)));
        assert_eq!(initial(2560.0, 1400.0), size(px(INITIAL_CAP_W), px(INITIAL_CAP_H)));
        // 4K 를 100% 배율로 — 상한이 작업 영역을 따라 올라간다.
        assert_eq!(initial(3840.0, 2120.0).height, px(1060.0));
        // 울트라와이드 — 가로만 긴 창이 되지 않는다.
        let wide = initial(5120.0, 1400.0);
        assert!(wide.width <= wide.height * (INITIAL_MAX_ASPECT + 0.01), "{wide:?}");
        // 어떤 화면에서도 최소 크기는 지킨다.
        assert_eq!(initial(400.0, 300.0), min_window_size());
    }

    #[test]
    fn size_shrinks_to_work_area_but_not_below_minimum() {
        let work = size(px(1280.0), px(680.0));
        assert_eq!(fit_size(size(px(2000.0), px(600.0)), work), size(px(1280.0), px(600.0)));
        assert_eq!(fit_size(size(px(800.0), px(500.0)), work), size(px(800.0), px(500.0)));
        assert_eq!(fit_size(size(px(1.0), px(1.0)), work), min_window_size());
        assert_eq!(fit_size(size(px(800.0), px(500.0)), size(px(10.0), px(10.0))), min_window_size());
    }

    #[test]
    fn cascade_steps_then_wraps_at_work_area_edges() {
        let window = size(px(1000.0), px(700.0));
        let next = cascade_origin(point(px(-2000.0), px(0.0)), window, 28.0, area());
        assert_eq!(next, point(px(-1972.0), px(28.0)));
        // 오른쪽으로 넘치면 가로만 처음으로.
        let next = cascade_origin(point(px(-1010.0), px(0.0)), window, 28.0, area());
        assert_eq!(next, point(px(-2560.0), px(28.0)));
        // 아래로 넘치면 세로만 처음으로.
        let next = cascade_origin(point(px(-2000.0), px(950.0)), window, 28.0, area());
        assert_eq!(next, point(px(-1972.0), px(-450.0)));
    }
}
