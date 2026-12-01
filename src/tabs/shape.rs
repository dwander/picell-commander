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

use gpui::{Bounds, Path, PathBuilder, Pixels, Point, point, px};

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

/// `body` 몸통에 대한 탭 외곽선. 첫 점과 이어지는 선분들 — 닫으면 바닥선이 된다.
pub fn outline(body: Bounds<Pixels>) -> (Point<Pixels>, Vec<Segment>) {
    let x0 = body.left().as_f32();
    let x1 = body.right().as_f32();
    let y0 = body.top().as_f32();
    let y1 = body.bottom().as_f32();
    // 몸통이 아주 작으면 반지름을 몸통에 맞춰 줄인다 — 곡선끼리 엇갈리지 않게.
    let r = TOP_RADIUS.min((x1 - x0) / 2.0).min(y1 - y0);
    let f = FLARE.min(y1 - y0 - r).max(0.0);
    let (kr, kf) = (KAPPA * r, KAPPA * f);
    let p = |x: f32, y: f32| point(px(x), px(y));

    let start = p(x0 - f, y1);
    let segments = vec![
        // 왼쪽 헤일로: 중심 (x0 − f, y1 − f) 원의 아래 → 오른쪽.
        Segment::Cubic(p(x0, y1 - f), p(x0 - f + kf, y1), p(x0, y1 - f + kf)),
        Segment::Line(p(x0, y0 + r)),
        // 왼쪽 위 모서리: 중심 (x0 + r, y0 + r).
        Segment::Cubic(p(x0 + r, y0), p(x0, y0 + r - kr), p(x0 + r - kr, y0)),
        Segment::Line(p(x1 - r, y0)),
        // 오른쪽 위 모서리: 중심 (x1 − r, y0 + r).
        Segment::Cubic(p(x1, y0 + r), p(x1 - r + kr, y0), p(x1, y0 + r - kr)),
        Segment::Line(p(x1, y1 - f)),
        // 오른쪽 헤일로: 중심 (x1 + f, y1 − f) 원의 왼쪽 → 아래.
        Segment::Cubic(p(x1 + f, y1), p(x1, y1 - f + kf), p(x1 + f - kf, y1)),
    ];
    (start, segments)
}

/// 채우기용 탭 경로 — 닫으면 바닥선이 된다.
pub fn fill_path(body: Bounds<Pixels>) -> Option<Path> {
    let (start, segments) = outline(body);
    let mut builder = PathBuilder::fill();
    builder.move_to(start);
    for segment in segments {
        match segment {
            Segment::Line(to) => builder.line_to(to),
            Segment::Cubic(to, a, b) => builder.cubic_bezier_to(to, a, b),
        }
    }
    builder.close();
    builder.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn end(segment: &Segment) -> Point<Pixels> {
        match *segment {
            Segment::Line(to) | Segment::Cubic(to, _, _) => to,
        }
    }

    #[test]
    fn outline_flares_beyond_body_at_bottom() {
        let body = Bounds::new(point(px(100.), px(10.)), size(px(200.), px(30.)));
        let (start, segments) = outline(body);
        assert_eq!(start, point(px(100. - FLARE), px(40.)));
        let last = end(segments.last().unwrap());
        assert_eq!(last, point(px(300. + FLARE), px(40.)));
        // 몸통 위 끝을 넘지 않는다.
        assert!(segments.iter().all(|s| end(s).y >= px(10.)));
    }

    #[test]
    fn tiny_body_shrinks_radii() {
        let body = Bounds::new(point(px(0.), px(0.)), size(px(6.), px(30.)));
        let (_, segments) = outline(body);
        // 위 모서리 두 곡선이 한가운데서 만난다 — 엇갈리지 않는다.
        let top_left_end = end(&segments[2]);
        let top_right_start = end(&segments[3]);
        assert!(top_left_end.x <= top_right_start.x);
    }
}
