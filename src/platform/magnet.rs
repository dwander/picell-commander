//! 창 가장자리 자석의 계산 — 순수 함수. 거는 자리는 [`super::install_edge_magnet`](OS 가 창을 옮길 때)와
//! [`super::magnetize`](앱이 창을 옮길 때) 둘이고 판정은 여기 하나다. (picell-gpui `ui::window_edge_snap` 에서 가져왔다.)
//!
//! 창을 모니터 끝에 손으로 정확히 맞추기는 어렵다 — 몇 px 모자라거나 넘치기 일쑤다. 그래서 창의 변이 안쪽에서
//! [`ATTRACT_DISTANCE`] 안으로 다가오면 그 끝으로 끌어당긴다.
//! - **바깥은 관여하지 않는다.** 끝을 넘어 더 당기면 그때부터는 커서를 그대로 따라간다 — 일부러 걸쳐 두거나 옆 모니터로
//!   넘기는 것을 붙들지 않는다(picell-gpui 에서 정한 사용자 결정).
//! - 끝은 두 벌 — 창이 가장 많이 걸친 모니터의 끝과 그 작업 영역(작업 표시줄 제외)의 끝. 붙을 수 있는 것 중 가장 가까운
//!   끝에 붙는다. 축마다 따로 본다(구석이면 두 축 다).
//!
//! 놓은 뒤에 맞추지 않고 끄는 도중에 붙이는 건, 붙을 자리가 손을 떼기 전에 보여야 정확히 놓을 수 있어서다.

use gpui::{Bounds, Pixels, Point, point, px};

/// 창의 변이 안쪽에서 이만큼(논리 px) 가까워지면 화면 끝으로 끌어당긴다.
#[cfg_attr(not(any(target_os = "windows", target_os = "macos")), expect(dead_code, reason = "창을 옮기는 OS 에서만 쓴다"))]
pub const ATTRACT_DISTANCE: f32 = 16.0;

/// 눈에 보이는 창 사각형 `window` 를 얼마나 밀까. `edges` 는 붙을 수 있는 화면 사각형들, 모두 화면 공간.
/// 붙을 끝이 없는 축은 0 — 창은 커서를 그대로 따라간다.
#[cfg_attr(not(any(target_os = "windows", target_os = "macos", test)), expect(dead_code, reason = "창을 옮기는 OS 에서만 쓴다"))]
pub fn shift(window: Bounds<Pixels>, edges: &[Bounds<Pixels>], attract: f32) -> Point<Pixels> {
    let horizontal = |r: &Bounds<Pixels>| (r.left().as_f32(), r.right().as_f32());
    let vertical = |r: &Bounds<Pixels>| (r.top().as_f32(), r.bottom().as_f32());
    let dx = axis_shift(horizontal(&window), edges.iter().map(horizontal), attract);
    let dy = axis_shift(vertical(&window), edges.iter().map(vertical), attract);
    point(px(dx), px(dy))
}

/// 한 축 — 창의 두 변을 각 화면 구간의 같은 쪽 끝과 견줘, 안쪽에서 `attract` 안으로 다가온 변이 있으면 그 끝까지의
/// 거리를 돌려준다. 끝을 이미 넘은 변은 보지 않는다. 여럿이면 가장 가까운 끝.
fn axis_shift((win_lo, win_hi): (f32, f32), screens: impl Iterator<Item = (f32, f32)>, attract: f32) -> f32 {
    screens
        .flat_map(|(lo, hi)| {
            // 낮은 쪽 끝으로는 뒤로(0 이하), 높은 쪽 끝으로는 앞으로(0 이상) 밀어야 변이 안쪽에 있던 것이다.
            let (lo, hi) = (lo - win_lo, hi - win_hi);
            [(lo <= 0.0).then_some(lo), (hi >= 0.0).then_some(hi)]
        })
        .flatten()
        .filter(|shift| shift.abs() <= attract)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    const ATTRACT: f32 = 16.0;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    /// 1920×1080 모니터, 아래에 48px 작업 표시줄.
    fn screens() -> [Bounds<Pixels>; 2] {
        [rect(0.0, 0.0, 1920.0, 1080.0), rect(0.0, 0.0, 1920.0, 1032.0)]
    }

    /// 가로는 어느 끝에서도 먼 창의 세로 이동량.
    fn vertical(top: f32, height: f32) -> f32 {
        let moved = shift(rect(500.0, top, 800.0, height), &screens(), ATTRACT);
        assert_eq!(moved.x, px(0.0));
        moved.y.as_f32()
    }

    #[test]
    fn pulls_nearby_edge_from_inside() {
        // 위 끝에서 12px 안쪽 → 위로 12. 작업 표시줄 윗변에서 10px 위 → 아래로 10.
        assert_eq!(vertical(12.0, 600.0), -12.0);
        assert_eq!(vertical(422.0, 600.0), 10.0);
        // 끌어당기는 거리 경계.
        assert_eq!(vertical(16.0, 600.0), -16.0);
        assert_eq!(vertical(17.0, 600.0), 0.0);
    }

    #[test]
    fn leaves_windows_past_the_edge_alone() {
        assert_eq!(vertical(-1.0, 600.0), 0.0);
        assert_eq!(vertical(-20.0, 600.0), 0.0);
        // 화면 아래로 10px 넘김.
        assert_eq!(vertical(490.0, 600.0), 0.0);
    }

    #[test]
    fn taskbar_top_and_screen_bottom_are_separate_edges() {
        // 작업 표시줄에 20px 걸침 — 그 윗변은 넘었고 화면 끝(28px 아래)은 멀다.
        assert_eq!(vertical(452.0, 600.0), 0.0);
        // 작업 표시줄 뒤로 40px — 넘은 윗변은 빼고 화면 끝(8px 아래)이 끌어당긴다.
        assert_eq!(vertical(472.0, 600.0), 8.0);
    }

    #[test]
    fn corner_pulls_both_axes_and_negative_origin_monitor_works() {
        let moved = shift(rect(8.0, 5.0, 800.0, 600.0), &screens(), ATTRACT);
        assert_eq!(moved, point(px(-8.0), px(-5.0)));
        // 왼쪽 보조 모니터(원점 음수) — 오른쪽 끝에서 6px 안쪽.
        let left = [rect(-2560.0, -450.0, 2560.0, 1440.0)];
        let moved = shift(rect(-806.0, 0.0, 800.0, 600.0), &left, ATTRACT);
        assert_eq!(moved, point(px(6.0), px(0.0)));
    }

    #[test]
    fn already_aligned_or_far_stays() {
        assert_eq!(vertical(200.0, 600.0), 0.0);
        assert_eq!(vertical(0.0, 600.0), 0.0);
        assert_eq!(vertical(432.0, 600.0), 0.0);
    }
}
