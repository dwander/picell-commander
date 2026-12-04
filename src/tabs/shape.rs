//! 탭 모양 — 크롬 탭처럼 위 모서리는 둥글고, 아래 모서리는 바깥으로 둥글게 퍼지는 헤일로를 가진
//! 벡터 경로.
//!
//! ```text
//!        ╭──────────────╮        ← 위 모서리: 반지름 TOP_RADIUS 로 볼록
//!        │              │
//!   ╭────╯              ╰────╮   ← 아래 모서리: 몸통 밖으로 FLARE 만큼 오목하게 퍼진다
//! ```
//!
//! 몸통(`body`)은 탭의 배치 사각형이고, 헤일로는 그 양옆으로 [`FLARE`] 만큼 넘친다. 고른 탭은 아래 도구줄과
//! 같은 색이라 헤일로가 탭과 도구줄을 한 면으로 잇는다.
//!
//! 틀 경계의 선들([`crate::ui::frame_edge`])은 고른 탭이 같은 외곽선을 선마다 바깥(틀 쪽)으로 민 열린 경로로 긋는다
//! ([`stroke_path`]) — 양 끝이 타이틀바 아래 끝의 곧은 선 한가운데에 닿아 한 줄로 이어진다.

use gpui::{Bounds, Path, PathBuilder, Pixels, Point, point, px, size};

/// 위 모서리 반지름(px).
pub const TOP_RADIUS: f32 = 8.0;
/// 아래 헤일로가 몸통 밖으로 퍼지는 폭(px) — 오목한 사분원의 반지름.
pub const FLARE: f32 = 8.0;

/// 사분원을 3차 베지어로 근사하는 제어점 비율 — 4/3·(√2 − 1).
const KAPPA: f32 = 0.552_284_7;

/// 탭 외곽선의 점열 — 그리기 경로와 시험이 함께 쓴다.
///
/// 순서: 왼쪽 헤일로 아래 끝 → (오목) → 몸통 왼쪽 → (볼록) → 위 → (볼록) → 몸통 오른쪽 → (오목) →
/// 오른쪽 헤일로 아래 끝. 각 곡선은 `(끝점, 제어점1, 제어점2)` 이다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    Line(Point<Pixels>),
    Cubic(Point<Pixels>, Point<Pixels>, Point<Pixels>),
}

/// 몸통 크기에 맞춘 위 모서리 반지름과 헤일로 폭 — 몸통이 아주 작으면 줄인다(곡선끼리 엇갈리지 않게).
fn radii(body: Bounds<Pixels>) -> (f32, f32) {
    let (w, h) = (body.size.width.as_f32(), body.size.height.as_f32());
    let r = TOP_RADIUS.min(w / 2.0).min(h);
    (r, FLARE.min(h - r).max(0.0))
}

/// `body` 몸통에 대한 탭 외곽선을 바깥으로 `offset` 만큼 민 것. 첫 점과 이어지는 선분들 — 닫으면 바닥선이 된다.
///
/// `offset` 0 은 채우기 경계 그대로다. 밀면 곡선의 중심은 그대로 두고 볼록한 위 모서리는 반지름이 커지고 오목한 헤일로는
/// 작아진다 — 어디서나 채우기 경계와 `offset` 만큼 떨어진 평행선이다. 양 끝은 몸통 아래 끝보다 `offset` 위에 있다.
pub fn outline(body: Bounds<Pixels>, offset: f32) -> (Point<Pixels>, Vec<Segment>) {
    let x0 = body.left().as_f32();
    let x1 = body.right().as_f32();
    let y0 = body.top().as_f32();
    let y1 = body.bottom().as_f32();
    let (r, f) = radii(body);
    let d = offset.clamp(0.0, f);
    let (kr, kf) = (KAPPA * (r + d), KAPPA * (f - d));
    // 민 외곽선의 왼쪽·오른쪽·위 변과 헤일로 바닥.
    let (left, right, top, base) = (x0 - d, x1 + d, y0 - d, y1 - d);
    let p = |x: f32, y: f32| point(px(x), px(y));

    let start = p(x0 - f, base);
    let segments = vec![
        // 왼쪽 헤일로: 중심 (x0 − f, y1 − f) 원의 아래 → 오른쪽.
        Segment::Cubic(p(left, y1 - f), p(x0 - f + kf, base), p(left, y1 - f + kf)),
        Segment::Line(p(left, y0 + r)),
        // 왼쪽 위 모서리: 중심 (x0 + r, y0 + r).
        Segment::Cubic(p(x0 + r, top), p(left, y0 + r - kr), p(x0 + r - kr, top)),
        Segment::Line(p(x1 - r, top)),
        // 오른쪽 위 모서리: 중심 (x1 − r, y0 + r).
        Segment::Cubic(p(right, y0 + r), p(x1 - r + kr, top), p(right, y0 + r - kr)),
        Segment::Line(p(right, y1 - f)),
        // 오른쪽 헤일로: 중심 (x1 + f, y1 − f) 원의 왼쪽 → 아래.
        Segment::Cubic(p(x1 + f, base), p(right, y1 - f + kf), p(x1 + f - kf, base)),
    ];
    (start, segments)
}

fn trace(mut builder: PathBuilder, (start, segments): (Point<Pixels>, Vec<Segment>), close: bool) -> Option<Path> {
    builder.move_to(start);
    for segment in segments {
        match segment {
            Segment::Line(to) => builder.line_to(to),
            Segment::Cubic(to, a, b) => builder.cubic_bezier_to(to, a, b),
        }
    }
    if close {
        builder.close();
    }
    builder.build().ok()
}

/// 채우기용 탭 경로 — 닫으면 바닥선이 된다.
pub fn fill_path(body: Bounds<Pixels>) -> Option<Path> {
    trace(PathBuilder::fill(), outline(body, 0.0), true)
}

/// 탭 윤곽선 — 채우기 경계에서 바깥(틀 쪽)으로 `offset` 떨어진 곳을 가운데로 `width` 두께로 긋는 열린 경로. 바닥은
/// 긋지 않는다(탭이 도구줄과 한 면으로 이어진다). 양 끝은 몸통 아래 끝에서 `offset` 위 — 타이틀바 아래 끝의 같은
/// 선이 거기서 이어진다.
pub fn stroke_path(body: Bounds<Pixels>, offset: f32, width: f32) -> Option<Path> {
    trace(PathBuilder::stroke(px(width)), outline(body, offset), false)
}

/// 몸통과 양옆 헤일로 밑을 곧게 지나는 띠 — 가운데가 몸통 아래 끝에서 `offset` 위, 두께 `width`. 틀 위에 떠 있는
/// 탭(호버) 밑으로 타이틀바 아래 끝의 선을 잇는다.
pub fn base_line(body: Bounds<Pixels>, offset: f32, width: f32) -> Bounds<Pixels> {
    let (_, f) = radii(body);
    Bounds::new(
        point(body.left() - px(f), body.bottom() - px(offset + width / 2.0)),
        size(body.size.width + px(2.0 * f), px(width)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(segment: &Segment) -> Point<Pixels> {
        match *segment {
            Segment::Line(to) | Segment::Cubic(to, _, _) => to,
        }
    }

    fn body() -> Bounds<Pixels> {
        Bounds::new(point(px(100.), px(10.)), size(px(200.), px(30.)))
    }

    #[test]
    fn outline_flares_beyond_body_at_bottom() {
        let (start, segments) = outline(body(), 0.0);
        assert_eq!(start, point(px(100. - FLARE), px(40.)));
        let last = end(segments.last().unwrap());
        assert_eq!(last, point(px(300. + FLARE), px(40.)));
        // 몸통 위 끝을 넘지 않는다.
        assert!(segments.iter().all(|s| end(s).y >= px(10.)));
    }

    #[test]
    fn offset_outline_runs_parallel_outside_body() {
        let d = 0.5;
        let (start, segments) = outline(body(), d);
        // 양 끝은 헤일로 바닥 그대로의 x 에서, 몸통 아래 끝보다 d 위 — 경계선 띠의 한가운데.
        assert_eq!(start, point(px(100. - FLARE), px(40. - d)));
        assert_eq!(end(segments.last().unwrap()), point(px(300. + FLARE), px(40. - d)));
        // 옆 변·위 변은 몸통 밖으로 d.
        assert_eq!(end(&segments[1]).x, px(100. - d));
        assert_eq!(end(&segments[3]).y, px(10. - d));
        assert_eq!(end(&segments[5]).x, px(300. + d));
    }

    #[test]
    fn base_line_spans_flares_at_bottom() {
        let line = base_line(body(), 0.5, 1.0);
        assert_eq!(line.left(), px(100. - FLARE));
        assert_eq!(line.right(), px(300. + FLARE));
        assert_eq!(line.bottom(), px(40.));
        assert_eq!(line.size.height, px(1.));
        // 바깥 선은 안쪽 선 위에 쌓인다.
        assert_eq!(base_line(body(), 1.5, 1.0).bottom(), px(39.));
    }

    #[test]
    fn tiny_body_shrinks_radii() {
        let body = Bounds::new(point(px(0.), px(0.)), size(px(6.), px(30.)));
        let (_, segments) = outline(body, 0.0);
        // 위 모서리 두 곡선이 한가운데서 만난다 — 엇갈리지 않는다.
        let top_left_end = end(&segments[2]);
        let top_right_start = end(&segments[3]);
        assert!(top_left_end.x <= top_right_start.x);
    }
}
